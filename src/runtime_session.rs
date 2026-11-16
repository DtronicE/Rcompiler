#[path = "runtime_session/expression.rs"]
mod expression;

use crate::evaluator::{GameAction, RuntimeError, Value};
use crate::lexer::SourceLocation;
use crate::parser::{Direction, Expr, Statement};
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};
use expression::{ExpressionMachine, ExpressionProgress};
use std::collections::{HashMap, HashSet};

const MAX_EXECUTION_STEPS: usize = 100_000;
const MAX_CALL_DEPTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSessionStatus {
    Ready,
    Running,
    Paused,
    Completed,
    Stopped,
    Failed,
}

impl RuntimeSessionStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Stopped | Self::Failed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeFrameKind {
    Program,
    Branch,
    Repeat { count: i64, iteration: i64 },
    While { iteration: i64 },
    Function { name: String },
}

#[derive(Debug, Clone)]
struct RuntimeFunction {
    parameters: Vec<String>,
    body: Vec<Statement>,
}

#[derive(Debug, Clone)]
struct PendingReturn {
    value: Value,
}

#[derive(Debug, Clone)]
enum ExpressionContinuation {
    Set {
        name: String,
    },
    Const {
        name: String,
    },
    MoveDirection {
        distance: Expr,
    },
    MoveDistance {
        direction: Direction,
    },
    StatementCallArguments {
        name: String,
        arguments: Vec<Expr>,
        next_argument_index: usize,
        evaluated_arguments: Vec<Value>,
        caller_variables: HashMap<String, Value>,
    },
    Show,
    Repeat {
        body: Vec<Statement>,
    },
    While {
        body: Vec<Statement>,
        condition: Expr,
        iteration: i64,
        initial: bool,
    },
    If {
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },
    Return,
}

#[derive(Debug, Clone)]
struct PendingExpression {
    machine: ExpressionMachine,
    continuation: ExpressionContinuation,
    statement_location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub struct ExecutionFrame {
    statements: Vec<Statement>,
    next_statement_index: usize,
    scope: ExecutionScope,
    call_depth: usize,
    kind: RuntimeFrameKind,
    location: Option<SourceLocation>,
    condition: Option<Expr>,
    local_variables: Option<HashMap<String, Value>>,
    returns_expression_value: bool,
}

impl ExecutionFrame {
    fn new_program(statements: Vec<Statement>) -> Self {
        Self {
            statements,
            next_statement_index: 0,
            scope: ExecutionScope::Global,
            call_depth: 0,
            kind: RuntimeFrameKind::Program,
            location: None,
            condition: None,
            local_variables: None,
            returns_expression_value: false,
        }
    }

    fn new_branch(statements: &[Statement], scope: ExecutionScope, call_depth: usize) -> Self {
        Self {
            statements: statements.to_vec(),
            next_statement_index: 0,
            scope,
            call_depth,
            kind: RuntimeFrameKind::Branch,
            location: None,
            condition: None,
            local_variables: None,
            returns_expression_value: false,
        }
    }

    fn new_repeat(
        statements: &[Statement],
        count: i64,
        scope: ExecutionScope,
        call_depth: usize,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            statements: statements.to_vec(),
            next_statement_index: 0,
            scope,
            call_depth,
            kind: RuntimeFrameKind::Repeat {
                count,
                iteration: 1,
            },
            location,
            condition: None,
            local_variables: None,
            returns_expression_value: false,
        }
    }

    fn new_while(
        statements: &[Statement],
        condition: &Expr,
        scope: ExecutionScope,
        call_depth: usize,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            statements: statements.to_vec(),
            next_statement_index: 0,
            scope,
            call_depth,
            kind: RuntimeFrameKind::While { iteration: 1 },
            location,
            condition: Some(condition.clone()),
            local_variables: None,
            returns_expression_value: false,
        }
    }

    fn new_function(
        name: String,
        body: &[Statement],
        call_depth: usize,
        local_variables: HashMap<String, Value>,
        location: Option<SourceLocation>,
        returns_expression_value: bool,
    ) -> Self {
        Self {
            statements: body.to_vec(),
            next_statement_index: 0,
            scope: ExecutionScope::Function { name: name.clone() },
            call_depth,
            kind: RuntimeFrameKind::Function { name },
            location,
            condition: None,
            local_variables: Some(local_variables),
            returns_expression_value,
        }
    }

    pub fn kind(&self) -> &RuntimeFrameKind {
        &self.kind
    }

    pub fn scope(&self) -> &ExecutionScope {
        &self.scope
    }

    pub fn statement_count(&self) -> usize {
        self.statements.len()
    }

    pub fn next_statement_index(&self) -> usize {
        self.next_statement_index
    }

    pub fn call_depth(&self) -> usize {
        self.call_depth
    }

    pub fn is_exhausted(&self) -> bool {
        self.next_statement_index >= self.statements.len()
    }
}

#[derive(Debug)]
pub struct RuntimeSession {
    frames: Vec<ExecutionFrame>,
    variables: HashMap<String, Value>,
    constants: HashSet<String>,
    functions: HashMap<String, RuntimeFunction>,
    pending_return: Option<PendingReturn>,
    pending_expressions: Vec<PendingExpression>,
    actions: Vec<GameAction>,
    snapshots: Vec<RuntimeSnapshot>,
    status: RuntimeSessionStatus,
    current_location: Option<SourceLocation>,
    error: Option<RuntimeError>,
    steps_executed: usize,
}

impl RuntimeSession {
    pub fn new(statements: &[Statement]) -> Self {
        Self {
            frames: vec![ExecutionFrame::new_program(statements.to_vec())],
            variables: HashMap::new(),
            constants: HashSet::new(),
            functions: HashMap::new(),
            pending_return: None,
            pending_expressions: Vec::new(),
            actions: Vec::new(),
            snapshots: Vec::new(),
            status: RuntimeSessionStatus::Ready,
            current_location: None,
            error: None,
            steps_executed: 0,
        }
    }

    fn active_variables(&self) -> &HashMap<String, Value> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.local_variables.as_ref())
            .unwrap_or(&self.variables)
    }

    fn active_variables_mut(&mut self) -> &mut HashMap<String, Value> {
        self.frames
            .iter_mut()
            .rev()
            .find_map(|frame| frame.local_variables.as_mut())
            .unwrap_or(&mut self.variables)
    }

    pub fn step(&mut self) -> RuntimeSessionStatus {
        if self.status.is_terminal() {
            return self.status;
        }

        match self.advance_exhausted_frames() {
            Ok(true) => return self.pause_or_complete(),
            Ok(false) => {}
            Err(error) => {
                self.fail(error);
                return self.status;
            }
        }

        let Some(frame) = self.frames.last() else {
            self.status = RuntimeSessionStatus::Completed;
            return self.status;
        };

        if frame.is_exhausted() {
            return self.pause_or_complete();
        }

        if self.steps_executed >= MAX_EXECUTION_STEPS {
            self.fail(RuntimeError::new(
                "Execution stopped: maximum execution steps exceeded",
            ));
            return self.status;
        }

        let statement = frame.statements[frame.next_statement_index].clone();

        if let Some(frame) = self.frames.last_mut() {
            frame.next_statement_index += 1;
        }

        self.status = RuntimeSessionStatus::Running;
        self.steps_executed += 1;
        self.current_location = Self::statement_location(&statement);

        let pending_expression_count = self.pending_expressions.len();

        if let Err(error) = self.execute_statement(&statement) {
            self.fail(error);
            return self.status;
        }

        if self.pending_expressions.len() == pending_expression_count {
            self.capture_snapshot();
        }

        if let Some(pending_return) = self.pending_return.take() {
            if let Err(error) = self.unwind_return(pending_return) {
                self.fail(error);
                return self.status;
            }
        }

        match self.advance_exhausted_frames() {
            Ok(_) => self.pause_or_complete(),
            Err(error) => {
                self.fail(error);
                self.status
            }
        }
    }

    fn pause_or_complete(&mut self) -> RuntimeSessionStatus {
        if self.frames.len() == 1
            && self.frames[0].kind == RuntimeFrameKind::Program
            && self.frames[0].is_exhausted()
        {
            self.status = RuntimeSessionStatus::Completed;
        } else {
            self.status = RuntimeSessionStatus::Paused;
        }

        self.status
    }

    fn consume_execution_step(&mut self) -> Result<(), RuntimeError> {
        if self.steps_executed >= MAX_EXECUTION_STEPS {
            return Err(self.runtime_error("Execution stopped: maximum execution steps exceeded"));
        }

        self.steps_executed += 1;
        Ok(())
    }

    fn advance_exhausted_frames(&mut self) -> Result<bool, RuntimeError> {
        loop {
            if self.frames.len() <= 1 {
                break;
            }

            let Some(frame) = self.frames.last() else {
                break;
            };

            if !frame.is_exhausted() {
                break;
            }

            match &frame.kind {
                RuntimeFrameKind::Repeat { count, iteration } => {
                    let count = *count;
                    let iteration = *iteration;
                    let location = frame.location.clone();

                    self.current_location = location;

                    if iteration < count {
                        self.consume_execution_step()?;

                        if let Some(frame) = self.frames.last_mut() {
                            frame.next_statement_index = 0;
                            frame.kind = RuntimeFrameKind::Repeat {
                                count,
                                iteration: iteration + 1,
                            };
                        }

                        self.push_action(GameAction::LoopIteration {
                            iteration: iteration + 1,
                            total: count,
                        });

                        self.capture_snapshot();
                        return Ok(true);
                    }

                    self.push_action(GameAction::LoopEnded { completed: true });
                    self.frames.pop();
                }

                RuntimeFrameKind::While { iteration } => {
                    let next_iteration = *iteration + 1;
                    let location = frame.location.clone();
                    let condition = frame.condition.clone().ok_or_else(|| {
                        self.runtime_error("While loop is missing its condition.")
                    })?;
                    let body = frame.statements.clone();

                    self.current_location = location.clone();
                    self.consume_execution_step()?;

                    let mut machine = ExpressionMachine::new(
                        &condition,
                        self.active_variables().clone(),
                        self.current_location.clone(),
                    );

                    match machine.advance()? {
                        ExpressionProgress::Complete(value) => {
                            self.apply_while_condition(
                                value,
                                &condition,
                                &body,
                                next_iteration,
                                false,
                            )?;
                        }
                        ExpressionProgress::Call {
                            name,
                            arguments,
                            location,
                        } => {
                            self.pending_expressions.push(PendingExpression {
                                machine,
                                continuation: ExpressionContinuation::While {
                                    body,
                                    condition,
                                    iteration: next_iteration,
                                    initial: false,
                                },
                                statement_location: self.current_location.clone(),
                            });

                            self.start_expression_call(name, arguments, location)?;
                        }
                    }

                    return Ok(true);
                }

                RuntimeFrameKind::Branch => {
                    self.frames.pop();
                }

                RuntimeFrameKind::Function { name } => {
                    if frame.returns_expression_value {
                        let name = name.clone();
                        return Err(self.runtime_error(format!(
                            "Function '{}' did not return a value.",
                            name
                        )));
                    }

                    let name = name.clone();
                    self.push_action(GameAction::FunctionEnded { name });
                    self.frames.pop();
                }

                _ => break,
            }
        }

        Ok(false)
    }

    fn unwind_return(&mut self, pending_return: PendingReturn) -> Result<(), RuntimeError> {
        loop {
            let frame = self.frames.last().ok_or_else(|| {
                self.runtime_error("Return encountered without an active function.")
            })?;

            match &frame.kind {
                RuntimeFrameKind::Branch => {
                    self.frames.pop();
                }

                RuntimeFrameKind::Repeat { .. } => {
                    let location = frame.location.clone();
                    self.current_location = location;
                    self.push_action(GameAction::LoopEnded { completed: false });
                    self.frames.pop();
                }

                RuntimeFrameKind::While { .. } => {
                    let location = frame.location.clone();
                    self.current_location = location;
                    self.push_action(GameAction::WhileEnded { completed: false });
                    self.frames.pop();
                }

                RuntimeFrameKind::Function { name } => {
                    let name = name.clone();
                    let call_location = frame.location.clone();
                    let returns_expression_value = frame.returns_expression_value;

                    self.current_location = call_location;
                    self.push_action(GameAction::FunctionReturned {
                        name: name.clone(),
                        value: pending_return.value.clone(),
                    });
                    self.push_action(GameAction::FunctionEnded { name });
                    self.frames.pop();

                    if returns_expression_value {
                        self.resume_pending_expression(pending_return.value)?;
                    }

                    return Ok(());
                }

                RuntimeFrameKind::Program => {
                    return Err(
                        self.runtime_error("Return statement can only be used inside a function")
                    );
                }
            }
        }
    }

    fn start_expression_call(
        &mut self,
        name: String,
        arguments: Vec<Value>,
        call_location: Option<SourceLocation>,
    ) -> Result<(), RuntimeError> {
        let function = self
            .functions
            .get(&name)
            .cloned()
            .ok_or_else(|| self.runtime_error(format!("Undefined function: '{}'.", name)))?;

        if arguments.len() != function.parameters.len() {
            return Err(self.runtime_error(format!(
                "Function '{}' expects {} argument(s), but received {}.",
                name,
                function.parameters.len(),
                arguments.len()
            )));
        }

        let parent_call_depth = self
            .frames
            .last()
            .map(ExecutionFrame::call_depth)
            .unwrap_or(0);

        if parent_call_depth >= MAX_CALL_DEPTH {
            return Err(self.runtime_error("Maximum function call depth exceeded."));
        }

        let caller_variables = self.active_variables().clone();
        let mut local_variables = caller_variables;

        for (parameter, argument) in function.parameters.iter().zip(arguments) {
            if self.constants.contains(parameter) {
                return Err(self.runtime_error(format!(
                    "Function parameter '{}' cannot shadow a constant.",
                    parameter
                )));
            }

            local_variables.insert(parameter.clone(), argument);
        }

        let location = call_location.or_else(|| self.current_location.clone());
        self.current_location = location.clone();

        self.push_action(GameAction::FunctionCalled { name: name.clone() });

        let function_frame = ExecutionFrame::new_function(
            name,
            &function.body,
            parent_call_depth + 1,
            local_variables,
            location,
            true,
        );

        self.frames.push(function_frame);
        Ok(())
    }

    fn begin_statement_call(&mut self, name: &str, arguments: &[Expr]) -> Result<(), RuntimeError> {
        let function = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| self.runtime_error(format!("Undefined function: '{}'.", name)))?;

        if arguments.len() != function.parameters.len() {
            return Err(self.runtime_error(format!(
                "Function '{}' expects {} argument(s), but received {}.",
                name,
                function.parameters.len(),
                arguments.len()
            )));
        }

        let parent_call_depth = self
            .frames
            .last()
            .map(ExecutionFrame::call_depth)
            .unwrap_or(0);

        if parent_call_depth >= MAX_CALL_DEPTH {
            return Err(self.runtime_error("Maximum function call depth exceeded."));
        }

        for parameter in &function.parameters {
            if self.constants.contains(parameter) {
                return Err(self.runtime_error(format!(
                    "Function parameter '{}' cannot shadow a constant.",
                    parameter
                )));
            }
        }

        let caller_variables = self.active_variables().clone();

        self.continue_statement_call_arguments(
            name.to_string(),
            arguments.to_vec(),
            0,
            Vec::new(),
            caller_variables,
            false,
        )
    }

    fn continue_statement_call_arguments(
        &mut self,
        name: String,
        arguments: Vec<Expr>,
        mut next_argument_index: usize,
        mut evaluated_arguments: Vec<Value>,
        caller_variables: HashMap<String, Value>,
        capture_snapshot: bool,
    ) -> Result<(), RuntimeError> {
        while next_argument_index < arguments.len() {
            let mut machine = ExpressionMachine::new(
                &arguments[next_argument_index],
                caller_variables.clone(),
                self.current_location.clone(),
            );

            match machine.advance()? {
                ExpressionProgress::Complete(value) => {
                    evaluated_arguments.push(value);
                    next_argument_index += 1;
                }
                ExpressionProgress::Call {
                    name: function_name,
                    arguments: function_arguments,
                    location,
                } => {
                    self.pending_expressions.push(PendingExpression {
                        machine,
                        continuation: ExpressionContinuation::StatementCallArguments {
                            name,
                            arguments,
                            next_argument_index,
                            evaluated_arguments,
                            caller_variables,
                        },
                        statement_location: self.current_location.clone(),
                    });

                    return self.start_expression_call(function_name, function_arguments, location);
                }
            }
        }

        let function = self
            .functions
            .get(&name)
            .cloned()
            .ok_or_else(|| self.runtime_error(format!("Undefined function: '{}'.", name)))?;

        let parent_call_depth = self
            .frames
            .last()
            .map(ExecutionFrame::call_depth)
            .unwrap_or(0);

        if parent_call_depth >= MAX_CALL_DEPTH {
            return Err(self.runtime_error("Maximum function call depth exceeded."));
        }

        let mut local_variables = caller_variables;

        for (parameter, argument) in function.parameters.iter().zip(evaluated_arguments) {
            local_variables.insert(parameter.clone(), argument);
        }

        self.push_action(GameAction::FunctionCalled { name: name.clone() });

        let function_frame = ExecutionFrame::new_function(
            name,
            &function.body,
            parent_call_depth + 1,
            local_variables,
            self.current_location.clone(),
            false,
        );

        self.frames.push(function_frame);

        if capture_snapshot {
            self.capture_snapshot();
        }

        Ok(())
    }
    fn begin_const_expression(
        &mut self,
        name: &str,
        expression: &Expr,
    ) -> Result<(), RuntimeError> {
        if self
            .current_scope()
            .is_some_and(|scope| matches!(scope, ExecutionScope::Function { .. }))
        {
            return Err(self.runtime_error("Constants cannot be declared inside functions."));
        }

        if self.constants.contains(name) {
            return Err(
                self.runtime_error(format!("Constant '{}' has already been declared.", name))
            );
        }

        if self.variables.contains_key(name) {
            return Err(self.runtime_error(format!(
                "Cannot declare constant '{}': a variable with this name already exists.",
                name
            )));
        }

        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.apply_const_value(name, value);
                Ok(())
            }
            ExpressionProgress::Call {
                name: function_name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::Const {
                        name: name.to_string(),
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(function_name, arguments, location)
            }
        }
    }

    fn apply_const_value(&mut self, name: &str, value: Value) {
        self.variables.insert(name.to_string(), value.clone());
        self.constants.insert(name.to_string());

        self.push_action(GameAction::VariableCreated {
            name: name.to_string(),
            value,
        });
    }

    fn begin_set_expression(&mut self, name: &str, expression: &Expr) -> Result<(), RuntimeError> {
        if self.constants.contains(name) {
            return Err(self.runtime_error(format!(
                "Cannot modify constant '{}'. Constants are immutable.",
                name
            )));
        }

        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.apply_set_value(name, value);
                Ok(())
            }
            ExpressionProgress::Call {
                name: function_name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::Set {
                        name: name.to_string(),
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(function_name, arguments, location)
            }
        }
    }

    fn begin_move_expression(
        &mut self,
        direction: &Expr,
        distance: &Expr,
    ) -> Result<(), RuntimeError> {
        let mut machine = ExpressionMachine::new(
            direction,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => self.apply_move_direction(value, distance),
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::MoveDirection {
                        distance: distance.clone(),
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn apply_move_direction(&mut self, value: Value, distance: &Expr) -> Result<(), RuntimeError> {
        let direction_name = match value {
            Value::String(value) => value,
            _ => {
                return Err(self.runtime_error("Movement direction must be a string."));
            }
        };

        let direction = match direction_name.as_str() {
            "up" => Direction::Up,
            "down" => Direction::Down,
            "left" => Direction::Left,
            "right" => Direction::Right,
            _ => {
                return Err(self
                    .runtime_error(format!("Invalid movement direction: '{}'.", direction_name)));
            }
        };

        let mut machine = ExpressionMachine::new(
            distance,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => self.apply_move_distance(direction, value),
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::MoveDistance { direction },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn apply_move_distance(
        &mut self,
        direction: Direction,
        value: Value,
    ) -> Result<(), RuntimeError> {
        let distance = match value {
            Value::Number(value) if value >= 0 => value,
            Value::Number(_) => {
                return Err(self.runtime_error("Movement distance cannot be negative."));
            }
            _ => {
                return Err(self.runtime_error("Movement distance must be a number."));
            }
        };

        self.push_action(GameAction::Move {
            direction,
            distance,
        });

        Ok(())
    }

    fn begin_show_expression(&mut self, expression: &Expr) -> Result<(), RuntimeError> {
        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.push_action(GameAction::Show { value });
                Ok(())
            }
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::Show,
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn begin_repeat_expression(
        &mut self,
        expression: &Expr,
        body: &[Statement],
    ) -> Result<(), RuntimeError> {
        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => self.apply_repeat_count(value, body),
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::Repeat {
                        body: body.to_vec(),
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn apply_repeat_count(&mut self, value: Value, body: &[Statement]) -> Result<(), RuntimeError> {
        let count = match value {
            Value::Number(number) => number,
            _ => return Err(self.runtime_error("Repeat count must be a number")),
        };

        if count < 0 {
            return Err(self.runtime_error("Repeat count cannot be negative"));
        }

        self.push_action(GameAction::LoopStarted { count });

        if count > 0 {
            let parent = self.frames.last().ok_or_else(|| {
                self.runtime_error("Cannot create a repeat loop without a parent frame.")
            })?;

            let repeat_frame = ExecutionFrame::new_repeat(
                body,
                count,
                parent.scope.clone(),
                parent.call_depth,
                self.current_location.clone(),
            );

            self.frames.push(repeat_frame);

            self.push_action(GameAction::LoopIteration {
                iteration: 1,
                total: count,
            });
        } else {
            self.push_action(GameAction::LoopEnded { completed: true });
        }

        Ok(())
    }

    fn begin_while_expression(
        &mut self,
        condition: &Expr,
        body: &[Statement],
    ) -> Result<(), RuntimeError> {
        self.push_action(GameAction::WhileStarted);
        self.consume_execution_step()?;

        let mut machine = ExpressionMachine::new(
            condition,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.apply_while_condition(value, condition, body, 1, true)
            }
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::While {
                        body: body.to_vec(),
                        condition: condition.clone(),
                        iteration: 1,
                        initial: true,
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn apply_while_condition(
        &mut self,
        value: Value,
        condition: &Expr,
        body: &[Statement],
        iteration: i64,
        initial: bool,
    ) -> Result<(), RuntimeError> {
        let should_continue = match value {
            Value::Boolean(value) => value,
            _ => {
                return Err(self.runtime_error("While condition must be a Boolean value"));
            }
        };

        if should_continue {
            if initial {
                let parent = self.frames.last().ok_or_else(|| {
                    self.runtime_error("Cannot create a while loop without a parent frame.")
                })?;

                let while_frame = ExecutionFrame::new_while(
                    body,
                    condition,
                    parent.scope.clone(),
                    parent.call_depth,
                    self.current_location.clone(),
                );

                self.frames.push(while_frame);
            } else {
                let frame = self.frames.last_mut().ok_or_else(|| {
                    RuntimeError::new("While loop frame was lost during condition evaluation.")
                })?;

                if !matches!(&frame.kind, RuntimeFrameKind::While { .. }) {
                    return Err(RuntimeError::new(
                        "Expected an active while loop frame during condition evaluation.",
                    ));
                }

                frame.next_statement_index = 0;
                frame.kind = RuntimeFrameKind::While { iteration };
            }

            self.push_action(GameAction::WhileIteration { iteration });

            if !initial {
                self.capture_snapshot();
            }
        } else {
            self.push_action(GameAction::WhileEnded { completed: true });

            if !initial {
                self.frames.pop();
            }
        }

        Ok(())
    }

    fn begin_if_expression(
        &mut self,
        expression: &Expr,
        then_branch: &[Statement],
        else_branch: &[Statement],
    ) -> Result<(), RuntimeError> {
        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.apply_if_condition(value, then_branch, else_branch)
            }
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::If {
                        then_branch: then_branch.to_vec(),
                        else_branch: else_branch.to_vec(),
                    },
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn begin_return_expression(&mut self, expression: &Expr) -> Result<(), RuntimeError> {
        let mut machine = ExpressionMachine::new(
            expression,
            self.active_variables().clone(),
            self.current_location.clone(),
        );

        match machine.advance()? {
            ExpressionProgress::Complete(value) => {
                self.pending_return = Some(PendingReturn { value });
                Ok(())
            }
            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => {
                self.pending_expressions.push(PendingExpression {
                    machine,
                    continuation: ExpressionContinuation::Return,
                    statement_location: self.current_location.clone(),
                });

                self.start_expression_call(name, arguments, location)
            }
        }
    }

    fn apply_if_condition(
        &mut self,
        value: Value,
        then_branch: &[Statement],
        else_branch: &[Statement],
    ) -> Result<(), RuntimeError> {
        let result = match value {
            Value::Boolean(value) => value,
            _ => return Err(self.runtime_error("If condition must be a Boolean value")),
        };

        self.push_action(GameAction::ConditionEvaluated { result });

        let selected_branch = if result { then_branch } else { else_branch };

        if !selected_branch.is_empty() {
            let parent = self.frames.last().ok_or_else(|| {
                self.runtime_error("Cannot create a branch without a parent frame.")
            })?;

            let branch_frame = ExecutionFrame::new_branch(
                selected_branch,
                parent.scope.clone(),
                parent.call_depth,
            );

            self.frames.push(branch_frame);
        }

        Ok(())
    }

    fn resume_pending_expression(&mut self, value: Value) -> Result<(), RuntimeError> {
        if self.pending_expressions.is_empty() {
            return Err(
                self.runtime_error("No pending expression is waiting for a function result.")
            );
        }

        let progress = {
            let pending = self
                .pending_expressions
                .last_mut()
                .expect("pending expression existence was checked");

            pending.machine.resume_with_value(value)?;
            pending.machine.advance()?
        };

        match progress {
            ExpressionProgress::Complete(value) => {
                let pending = self
                    .pending_expressions
                    .pop()
                    .ok_or_else(|| RuntimeError::new("Pending expression state was lost."))?;

                self.current_location = pending.statement_location;

                match pending.continuation {
                    ExpressionContinuation::Set { name } => {
                        self.apply_set_value(&name, value);
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::Const { name } => {
                        self.apply_const_value(&name, value);
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::MoveDirection { distance } => {
                        let pending_count = self.pending_expressions.len();

                        self.apply_move_direction(value, &distance)?;

                        if self.pending_expressions.len() == pending_count {
                            self.capture_snapshot();
                        }
                    }
                    ExpressionContinuation::MoveDistance { direction } => {
                        self.apply_move_distance(direction, value)?;
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::StatementCallArguments {
                        name,
                        arguments,
                        next_argument_index,
                        mut evaluated_arguments,
                        caller_variables,
                    } => {
                        evaluated_arguments.push(value);

                        self.continue_statement_call_arguments(
                            name,
                            arguments,
                            next_argument_index + 1,
                            evaluated_arguments,
                            caller_variables,
                            true,
                        )?;
                    }
                    ExpressionContinuation::Show => {
                        self.push_action(GameAction::Show { value });
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::Repeat { body } => {
                        self.apply_repeat_count(value, &body)?;
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::While {
                        body,
                        condition,
                        iteration,
                        initial,
                    } => {
                        self.apply_while_condition(value, &condition, &body, iteration, initial)?;
                    }
                    ExpressionContinuation::If {
                        then_branch,
                        else_branch,
                    } => {
                        self.apply_if_condition(value, &then_branch, &else_branch)?;
                        self.capture_snapshot();
                    }
                    ExpressionContinuation::Return => {
                        self.capture_snapshot();
                        self.unwind_return(PendingReturn { value })?;
                    }
                }

                Ok(())
            }

            ExpressionProgress::Call {
                name,
                arguments,
                location,
            } => self.start_expression_call(name, arguments, location),
        }
    }

    fn apply_set_value(&mut self, name: &str, value: Value) {
        let action = if self.active_variables().contains_key(name) {
            GameAction::VariableUpdated {
                name: name.to_string(),
                value: value.clone(),
            }
        } else {
            GameAction::VariableCreated {
                name: name.to_string(),
                value: value.clone(),
            }
        };

        self.active_variables_mut().insert(name.to_string(), value);

        self.push_action(action);
    }

    fn fail(&mut self, error: RuntimeError) {
        self.error = Some(error);
        self.status = RuntimeSessionStatus::Failed;
    }

    fn statement_location(statement: &Statement) -> Option<SourceLocation> {
        match statement {
            Statement::Located { location, .. } => Some(location.clone()),
            _ => None,
        }
    }

    fn execute_statement(&mut self, statement: &Statement) -> Result<(), RuntimeError> {
        match statement {
            Statement::Located {
                statement,
                location,
                ..
            } => {
                self.current_location = Some(location.clone());
                self.execute_statement(statement)
            }

            Statement::Set { name, value, .. } => self.begin_set_expression(name, value),

            Statement::Const { name, value, .. } => self.begin_const_expression(name, value),

            Statement::Show(expression) => self.begin_show_expression(expression),

            Statement::Move {
                direction,
                distance,
            } => self.begin_move_expression(direction, distance),

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => self.begin_if_expression(condition, then_branch, else_branch),

            Statement::Repeat { count, body } => self.begin_repeat_expression(count, body),

            Statement::While { condition, body } => self.begin_while_expression(condition, body),

            Statement::FunctionDefinition {
                name,
                parameters,
                body,
                ..
            } => {
                if self.functions.contains_key(name) {
                    return Err(self
                        .runtime_error(format!("Function '{}' has already been defined.", name)));
                }

                self.functions.insert(
                    name.clone(),
                    RuntimeFunction {
                        parameters: parameters.clone(),
                        body: body.clone(),
                    },
                );

                self.push_action(GameAction::FunctionDefined { name: name.clone() });
                Ok(())
            }

            Statement::FunctionCall { name, arguments } => {
                self.begin_statement_call(name, arguments)
            }

            Statement::Import { module } => Err(self.runtime_error(format!(
                "Module '{}' was not resolved before execution",
                module
            ))),

            Statement::SetIndex { .. } => {
                Err(self
                    .runtime_error("Indexed assignment is not yet supported by live execution."))
            }

            Statement::Return(expression) => {
                let in_function = self
                    .frames
                    .iter()
                    .any(|frame| matches!(frame.kind, RuntimeFrameKind::Function { .. }));

                if !in_function {
                    return Err(
                        self.runtime_error("Return statement can only be used inside a function")
                    );
                }

                if self.pending_return.is_some() {
                    return Err(self.runtime_error("A return operation is already pending."));
                }

                self.begin_return_expression(expression)
            }
        }
    }

    fn runtime_error(&self, message: impl Into<String>) -> RuntimeError {
        RuntimeError::new(message).with_location_if_missing(self.current_location.as_ref())
    }

    fn push_action(&mut self, action: GameAction) {
        if let Some(location) = &self.current_location {
            self.actions.push(GameAction::Located {
                action: Box::new(action),
                location: location.clone(),
            });
        } else {
            self.actions.push(action);
        }
    }

    fn capture_snapshot(&mut self) {
        let snapshot = RuntimeSnapshot {
            sequence: self.snapshots.len() + 1,
            after_event_sequence: self.actions.len(),
            variables: self.active_variables().clone(),
            constants: self.constants.clone(),
            scope: self
                .current_scope()
                .cloned()
                .unwrap_or(ExecutionScope::Global),
            location: self.current_location.clone(),
        };

        self.snapshots.push(snapshot);
    }

    pub fn stop(&mut self) -> RuntimeSessionStatus {
        if !self.status.is_terminal() {
            self.status = RuntimeSessionStatus::Stopped;
        }

        self.status
    }

    pub fn status(&self) -> RuntimeSessionStatus {
        self.status
    }

    pub fn is_finished(&self) -> bool {
        self.status.is_terminal()
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn current_frame(&self) -> Option<&ExecutionFrame> {
        self.frames.last()
    }

    pub fn frames(&self) -> &[ExecutionFrame] {
        &self.frames
    }

    pub fn variables(&self) -> &HashMap<String, Value> {
        self.active_variables()
    }

    pub fn get_variable(&self, name: &str) -> Option<&Value> {
        self.active_variables().get(name)
    }

    pub fn has_variable(&self, name: &str) -> bool {
        self.active_variables().contains_key(name)
    }

    pub fn variable_count(&self) -> usize {
        self.active_variables().len()
    }

    pub fn constants(&self) -> &HashSet<String> {
        &self.constants
    }

    pub fn is_constant(&self, name: &str) -> bool {
        self.active_variables().contains_key(name) && self.constants.contains(name)
    }

    pub fn current_scope(&self) -> Option<&ExecutionScope> {
        self.current_frame().map(ExecutionFrame::scope)
    }

    pub fn current_location(&self) -> Option<&SourceLocation> {
        self.current_location.as_ref()
    }

    pub fn actions(&self) -> &[GameAction] {
        &self.actions
    }

    pub fn snapshots(&self) -> &[RuntimeSnapshot] {
        &self.snapshots
    }

    pub fn error(&self) -> Option<&RuntimeError> {
        self.error.as_ref()
    }

    pub fn steps_executed(&self) -> usize {
        self.steps_executed
    }
}

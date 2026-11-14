use std::collections::{HashMap, HashSet};

use crate::evaluator::{GameAction, RuntimeError, Value};
use crate::lexer::SourceLocation;
use crate::parser::{Comparison, Direction, Expr, LogicalOperator, Operator, Statement};
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};

const MAX_EXECUTION_STEPS: usize = 100_000;

/// Lifecycle state of a live runtime execution session.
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

/// Identifies the purpose of an execution frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeFrameKind {
    Program,
    Branch,
    Repeat { count: i64, iteration: i64 },
    While { iteration: i64 },
    Function { name: String },
}

/// An explicit execution frame for a block of SEMA statements.
#[derive(Debug, Clone)]
pub struct ExecutionFrame {
    statements: Vec<Statement>,
    next_statement_index: usize,
    scope: ExecutionScope,
    call_depth: usize,
    kind: RuntimeFrameKind,
    location: Option<SourceLocation>,
    condition: Option<Expr>,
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

/// An independent live execution session.
///
/// Statements are executed incrementally. Each successful call to `step`
/// advances through at most one statement and one pending loop transition.
#[derive(Debug)]
pub struct RuntimeSession {
    frames: Vec<ExecutionFrame>,
    variables: HashMap<String, Value>,
    constants: HashSet<String>,
    actions: Vec<GameAction>,
    snapshots: Vec<RuntimeSnapshot>,
    status: RuntimeSessionStatus,
    current_location: Option<SourceLocation>,
    error: Option<RuntimeError>,
    steps_executed: usize,
}

impl RuntimeSession {
    /// Creates a new session without executing the program.
    pub fn new(statements: &[Statement]) -> Self {
        Self {
            frames: vec![ExecutionFrame::new_program(statements.to_vec())],
            variables: HashMap::new(),
            constants: HashSet::new(),
            actions: Vec::new(),
            snapshots: Vec::new(),
            status: RuntimeSessionStatus::Ready,
            current_location: None,
            error: None,
            steps_executed: 0,
        }
    }

    /// Executes at most one language statement and one pending loop transition.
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

        // Advance the owning frame before executing the statement.
        // If, Repeat, and While may push new frames.
        if let Some(frame) = self.frames.last_mut() {
            frame.next_statement_index += 1;
        }

        self.status = RuntimeSessionStatus::Running;
        self.steps_executed += 1;
        self.current_location = Self::statement_location(&statement);

        if let Err(error) = self.execute_statement(&statement) {
            self.fail(error);
            return self.status;
        }

        self.capture_snapshot();

        match self.advance_exhausted_frames() {
            Ok(_) => self.pause_or_complete(),
            Err(error) => {
                self.fail(error);
                self.status
            }
        }
    }

    /// Sets the session to Paused unless the program has completed.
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

    /// Counts an execution operation such as a loop transition or
    /// while-condition evaluation.
    fn consume_execution_step(&mut self) -> Result<(), RuntimeError> {
        if self.steps_executed >= MAX_EXECUTION_STEPS {
            return Err(self.runtime_error("Execution stopped: maximum execution steps exceeded"));
        }

        self.steps_executed += 1;
        Ok(())
    }

    /// Advances completed nested frames.
    ///
    /// Returns `true` when one loop transition has been performed and the
    /// caller should yield control. Branches and completed loop frames may
    /// be removed without yielding because they do not execute user code.
    ///
    /// Repeat iterations and while-condition evaluations yield individually,
    /// preventing empty loop bodies from monopolizing a single `step()` call.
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
                        // Every additional repeat iteration consumes an
                        // execution step, including iterations with empty
                        // bodies. This keeps empty loops within the safety cap.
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

                    self.current_location = location;

                    // Every reevaluation is a separate resumable operation.
                    self.consume_execution_step()?;

                    let value = Self::evaluate_expression(
                        &condition,
                        &self.variables,
                        self.current_location.clone(),
                    )?;

                    let should_continue = match value {
                        Value::Boolean(value) => value,
                        _ => {
                            return Err(
                                self.runtime_error("While condition must be a Boolean value")
                            );
                        }
                    };

                    if should_continue {
                        if let Some(frame) = self.frames.last_mut() {
                            frame.next_statement_index = 0;
                            frame.kind = RuntimeFrameKind::While {
                                iteration: next_iteration,
                            };
                        }

                        self.push_action(GameAction::WhileIteration {
                            iteration: next_iteration,
                        });

                        self.capture_snapshot();
                    } else {
                        self.push_action(GameAction::WhileEnded { completed: true });
                        self.frames.pop();
                    }

                    // Both true and false condition evaluations yield.
                    // The next step resumes from the updated frame stack.
                    return Ok(true);
                }

                RuntimeFrameKind::Branch => {
                    self.frames.pop();
                }

                _ => break,
            }
        }

        Ok(false)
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

            Statement::Set { name, value, .. } => {
                if self.constants.contains(name) {
                    return Err(self.runtime_error(format!(
                        "Cannot modify constant '{}'. Constants are immutable.",
                        name
                    )));
                }

                let value = Self::evaluate_expression(
                    value,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                let action = if self.variables.contains_key(name) {
                    GameAction::VariableUpdated {
                        name: name.clone(),
                        value: value.clone(),
                    }
                } else {
                    GameAction::VariableCreated {
                        name: name.clone(),
                        value: value.clone(),
                    }
                };

                self.variables.insert(name.clone(), value);
                self.push_action(action);
                Ok(())
            }

            Statement::Const { name, value, .. } => {
                if self.constants.contains(name) {
                    return Err(self
                        .runtime_error(format!("Constant '{}' has already been declared.", name)));
                }

                if self.variables.contains_key(name) {
                    return Err(self.runtime_error(format!(
                        "Cannot declare constant '{}': a variable with this name already exists.",
                        name
                    )));
                }

                let value = Self::evaluate_expression(
                    value,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                self.variables.insert(name.clone(), value.clone());
                self.constants.insert(name.clone());

                self.push_action(GameAction::VariableCreated {
                    name: name.clone(),
                    value,
                });

                Ok(())
            }

            Statement::Show(expression) => {
                let value = Self::evaluate_expression(
                    expression,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                self.push_action(GameAction::Show { value });
                Ok(())
            }

            Statement::Move {
                direction,
                distance,
            } => {
                let direction_value = Self::evaluate_expression(
                    direction,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                let distance_value = Self::evaluate_expression(
                    distance,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                let direction_name = match direction_value {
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
                        return Err(self.runtime_error(format!(
                            "Invalid movement direction: '{}'.",
                            direction_name
                        )));
                    }
                };

                let distance = match distance_value {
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

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_value = Self::evaluate_expression(
                    condition,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                let result = match condition_value {
                    Value::Boolean(value) => value,
                    _ => {
                        return Err(self.runtime_error("If condition must be a Boolean value"));
                    }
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

            Statement::Repeat { count, body } => {
                let value = Self::evaluate_expression(
                    count,
                    &self.variables,
                    self.current_location.clone(),
                )?;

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

            Statement::While { condition, body } => {
                self.push_action(GameAction::WhileStarted);

                // The initial condition evaluation is part of executing
                // the While statement.
                self.consume_execution_step()?;

                let value = Self::evaluate_expression(
                    condition,
                    &self.variables,
                    self.current_location.clone(),
                )?;

                let should_continue = match value {
                    Value::Boolean(value) => value,
                    _ => {
                        return Err(self.runtime_error("While condition must be a Boolean value"));
                    }
                };

                if should_continue {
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

                    self.push_action(GameAction::WhileIteration { iteration: 1 });
                } else {
                    self.push_action(GameAction::WhileEnded { completed: true });
                }

                Ok(())
            }

            Statement::Import { module } => Err(self.runtime_error(format!(
                "Module '{}' was not resolved before execution",
                module
            ))),

            Statement::SetIndex { .. } => {
                Err(self
                    .runtime_error("Indexed assignment is not yet supported by live execution."))
            }

            Statement::FunctionDefinition { .. }
            | Statement::FunctionCall { .. }
            | Statement::Return(_) => Err(self.runtime_error(
                "This statement is not yet supported by incremental live execution.",
            )),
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
            variables: self.variables.clone(),
            constants: self.constants.clone(),
            scope: self
                .current_scope()
                .cloned()
                .unwrap_or(ExecutionScope::Global),
            location: self.current_location.clone(),
        };

        self.snapshots.push(snapshot);
    }

    fn evaluate_expression(
        expression: &Expr,
        variables: &HashMap<String, Value>,
        inherited_location: Option<SourceLocation>,
    ) -> Result<Value, RuntimeError> {
        match expression {
            Expr::Located {
                expression,
                location,
                ..
            } => Self::evaluate_expression(expression, variables, Some(location.clone())),

            Expr::Number(value) => Ok(Value::Number(*value)),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),

            Expr::Variable(name) => {
                if let Some(value) = variables.get(name) {
                    return Ok(value.clone());
                }

                match name.as_str() {
                    "up" | "down" | "left" | "right" => Ok(Value::String(name.clone())),
                    _ => Err(Self::expression_error(
                        format!("Undefined variable: '{}'.", name),
                        inherited_location,
                    )),
                }
            }

            Expr::Array(elements) => {
                let mut values = Vec::with_capacity(elements.len());

                for element in elements {
                    values.push(Self::evaluate_expression(
                        element,
                        variables,
                        inherited_location.clone(),
                    )?);
                }

                Ok(Value::Array(values))
            }

            Expr::Index { array, index } => {
                let array =
                    Self::evaluate_expression(array, variables, inherited_location.clone())?;

                let index =
                    Self::evaluate_expression(index, variables, inherited_location.clone())?;

                let index = match index {
                    Value::Number(value) if value >= 0 => value as usize,
                    Value::Number(_) => {
                        return Err(Self::expression_error(
                            "Array index cannot be negative.",
                            inherited_location,
                        ));
                    }
                    _ => {
                        return Err(Self::expression_error(
                            "Array index must be a number.",
                            inherited_location,
                        ));
                    }
                };

                match array {
                    Value::Array(values) => values.get(index).cloned().ok_or_else(|| {
                        Self::expression_error(
                            format!("Array index {} is out of bounds.", index),
                            inherited_location,
                        )
                    }),
                    _ => Err(Self::expression_error(
                        "Cannot index a value that is not an array.",
                        inherited_location,
                    )),
                }
            }

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = Self::evaluate_expression(left, variables, inherited_location.clone())?;

                let right =
                    Self::evaluate_expression(right, variables, inherited_location.clone())?;

                let (Value::Number(left), Value::Number(right)) = (left, right) else {
                    return Err(Self::expression_error(
                        "Arithmetic operations require numbers.",
                        inherited_location,
                    ));
                };

                let result = match operator {
                    Operator::Add => left.checked_add(right),
                    Operator::Subtract => left.checked_sub(right),
                    Operator::Multiply => left.checked_mul(right),
                    Operator::Divide => {
                        if right == 0 {
                            return Err(Self::expression_error(
                                "Division by zero",
                                inherited_location,
                            ));
                        }
                        left.checked_div(right)
                    }
                };

                result.map(Value::Number).ok_or_else(|| {
                    Self::expression_error("Arithmetic overflow", inherited_location)
                })
            }

            Expr::Compare {
                left,
                operator,
                right,
            } => {
                let left = Self::evaluate_expression(left, variables, inherited_location.clone())?;

                let right =
                    Self::evaluate_expression(right, variables, inherited_location.clone())?;

                let result = match (&left, &right) {
                    (Value::Number(a), Value::Number(b)) => match operator {
                        Comparison::Equal => a == b,
                        Comparison::NotEqual => a != b,
                        Comparison::Less => a < b,
                        Comparison::Greater => a > b,
                        Comparison::LessEqual => a <= b,
                        Comparison::GreaterEqual => a >= b,
                    },

                    (Value::String(a), Value::String(b)) => match operator {
                        Comparison::Equal => a == b,
                        Comparison::NotEqual => a != b,
                        _ => {
                            return Err(Self::expression_error(
                                "Strings only support equality comparisons.",
                                inherited_location,
                            ));
                        }
                    },

                    (Value::Boolean(a), Value::Boolean(b)) => match operator {
                        Comparison::Equal => a == b,
                        Comparison::NotEqual => a != b,
                        _ => {
                            return Err(Self::expression_error(
                                "Booleans only support equality comparisons.",
                                inherited_location,
                            ));
                        }
                    },

                    _ => {
                        return Err(Self::expression_error(
                            "Cannot compare values of different types.",
                            inherited_location,
                        ));
                    }
                };

                Ok(Value::Boolean(result))
            }

            Expr::Logical {
                left,
                operator,
                right,
            } => {
                let left = Self::evaluate_expression(left, variables, inherited_location.clone())?;

                let Value::Boolean(left) = left else {
                    return Err(Self::expression_error(
                        "Logical operations require boolean values.",
                        inherited_location,
                    ));
                };

                match operator {
                    LogicalOperator::And if !left => Ok(Value::Boolean(false)),
                    LogicalOperator::Or if left => Ok(Value::Boolean(true)),
                    _ => {
                        let right = Self::evaluate_expression(
                            right,
                            variables,
                            inherited_location.clone(),
                        )?;

                        match right {
                            Value::Boolean(value) => Ok(Value::Boolean(value)),
                            _ => Err(Self::expression_error(
                                "Logical operations require boolean values.",
                                inherited_location,
                            )),
                        }
                    }
                }
            }

            Expr::Not(inner) => {
                let value =
                    Self::evaluate_expression(inner, variables, inherited_location.clone())?;

                match value {
                    Value::Boolean(value) => Ok(Value::Boolean(!value)),
                    _ => Err(Self::expression_error(
                        "The not operator requires a boolean value.",
                        inherited_location,
                    )),
                }
            }

            Expr::FunctionCall { name, arguments } if name == "length" => {
                if arguments.len() != 1 {
                    return Err(Self::expression_error(
                        "length() expects exactly 1 argument.",
                        inherited_location,
                    ));
                }

                let value = Self::evaluate_expression(
                    &arguments[0],
                    variables,
                    inherited_location.clone(),
                )?;

                match value {
                    Value::Array(values) => {
                        let length = i64::try_from(values.len()).map_err(|_| {
                            Self::expression_error(
                                "Array is too large.",
                                inherited_location.clone(),
                            )
                        })?;

                        Ok(Value::Number(length))
                    }
                    _ => Err(Self::expression_error(
                        "length() expects an array.",
                        inherited_location,
                    )),
                }
            }

            Expr::FunctionCall { name, .. } => Err(Self::expression_error(
                format!(
                    "Function '{}' is not yet supported by incremental live execution.",
                    name
                ),
                inherited_location,
            )),
        }
    }

    fn expression_error(
        message: impl Into<String>,
        location: Option<SourceLocation>,
    ) -> RuntimeError {
        RuntimeError::new(message).with_location_if_missing(location.as_ref())
    }

    /// Stops the session without discarding its execution state or history.
    ///
    /// Completed, failed, and already stopped sessions remain unchanged.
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
        &self.variables
    }

    pub fn get_variable(&self, name: &str) -> Option<&Value> {
        self.variables.get(name)
    }

    pub fn has_variable(&self, name: &str) -> bool {
        self.variables.contains_key(name)
    }

    pub fn variable_count(&self) -> usize {
        self.variables.len()
    }

    pub fn constants(&self) -> &HashSet<String> {
        &self.constants
    }

    pub fn is_constant(&self, name: &str) -> bool {
        self.variables.contains_key(name) && self.constants.contains(name)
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

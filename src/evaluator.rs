use std::collections::{HashMap, HashSet};

use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::lexer::SourceLocation;
use crate::parser::{Comparison, Direction, Expr, LogicalOperator, Operator, Statement};
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};

const MAX_EXECUTION_STEPS: usize = 100_000;
const MAX_CALL_DEPTH: usize = 100;

/// A typed runtime execution error with its original source location.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeError {
    pub message: String,
    pub location: Option<SourceLocation>,
}

impl RuntimeError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            location: None,
        }
    }

    pub fn with_location_if_missing(mut self, location: Option<&SourceLocation>) -> Self {
        if self.location.is_none() {
            self.location = location.cloned();
        }

        self
    }

    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(
            "RUN001",
            "RUNTIME",
            DiagnosticSeverity::Error,
            self.message.clone(),
            "",
            self.location.clone(),
        )
    }
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}",
            self.diagnostic()
                .to_string()
                .replace(" --> line ", " --> Line ")
        )
    }
}

impl std::error::Error for RuntimeError {}

impl From<String> for RuntimeError {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl From<&str> for RuntimeError {
    fn from(message: &str) -> Self {
        Self::new(message)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(i64),
    String(String),
    Boolean(bool),
    Array(Vec<Value>),
}

#[derive(Debug, Clone)]
pub enum GameAction {
    Located {
        action: Box<GameAction>,
        location: SourceLocation,
    },
    VariableCreated {
        name: String,
        value: Value,
    },
    VariableUpdated {
        name: String,
        value: Value,
    },
    Show {
        value: Value,
    },
    ConditionEvaluated {
        result: bool,
    },
    Move {
        direction: Direction,
        distance: i64,
    },
    LoopStarted {
        count: i64,
    },
    LoopIteration {
        iteration: i64,
        total: i64,
    },
    LoopEnded {
        completed: bool,
    },
    WhileStarted,
    WhileIteration {
        iteration: i64,
    },
    WhileEnded {
        completed: bool,
    },
    FunctionDefined {
        name: String,
    },
    FunctionCalled {
        name: String,
    },
    FunctionReturned {
        name: String,
        value: Value,
    },
    FunctionEnded {
        name: String,
    },
}

#[derive(Clone)]
struct Function {
    parameters: Vec<String>,
    body: Vec<Statement>,
}

enum ExecutionFlow {
    Continue,
    Return(Value),
}

struct FunctionCallContext<'a> {
    actions: &'a mut Vec<GameAction>,
    snapshots: &'a mut Vec<RuntimeSnapshot>,
    collect_snapshots: bool,
    steps: &'a mut usize,
    call_depth: usize,
    scope: &'a ExecutionScope,
}

fn unwrap_statement(statement: &Statement) -> &Statement {
    match statement {
        Statement::Located { statement, .. } => unwrap_statement(statement),
        other => other,
    }
}

fn unwrap_expression(expression: &Expr) -> &Expr {
    match expression {
        Expr::Located { expression, .. } => unwrap_expression(expression),
        other => other,
    }
}

fn statement_location(statement: &Statement) -> Option<SourceLocation> {
    match statement {
        Statement::Located { location, .. } => Some(location.clone()),
        _ => None,
    }
}

fn attach_locations(actions: &mut [GameAction], start: usize, location: Option<&SourceLocation>) {
    let Some(location) = location else {
        return;
    };

    for action in &mut actions[start..] {
        let original = std::mem::replace(action, GameAction::WhileStarted);

        *action = match original {
            GameAction::Located { .. } => original,
            other => GameAction::Located {
                action: Box::new(other),
                location: location.clone(),
            },
        };
    }
}

/// Captures a copy of the current runtime state.
fn capture_snapshot(
    snapshots: &mut Vec<RuntimeSnapshot>,
    variables: &HashMap<String, Value>,
    constants: &HashSet<String>,
    scope: &ExecutionScope,
    location: Option<SourceLocation>,
) {
    snapshots.push(RuntimeSnapshot {
        sequence: snapshots.len() + 1,
        variables: variables.clone(),
        constants: constants.clone(),
        scope: scope.clone(),
        location,
    });
}

/// Executes a program using the shared evaluator.
///
/// Snapshot collection is explicitly enabled or disabled by the caller.
fn execute_program(
    statements: &[Statement],
    collect_snapshots: bool,
) -> Result<(Vec<GameAction>, Vec<RuntimeSnapshot>), RuntimeError> {
    let mut variables = HashMap::new();
    let mut constants = HashSet::new();
    let mut functions: HashMap<String, Function> = HashMap::new();

    let mut actions = Vec::new();
    let mut snapshots = Vec::new();
    let mut steps = 0;
    let scope = ExecutionScope::Global;

    execute_statements(
        statements,
        &mut variables,
        &mut constants,
        &mut functions,
        &mut actions,
        &mut snapshots,
        collect_snapshots,
        &mut steps,
        0,
        &scope,
    )?;

    Ok((actions, snapshots))
}

/// Executes statements and returns runtime actions and state snapshots.
pub fn evaluate_with_runtime_snapshots(
    statements: &[Statement],
) -> Result<(Vec<GameAction>, Vec<RuntimeSnapshot>), RuntimeError> {
    execute_program(statements, true)
}

/// Executes compiled statements without collecting runtime snapshots.
pub fn evaluate_with_runtime_errors(
    statements: &[Statement],
) -> Result<Vec<GameAction>, RuntimeError> {
    execute_program(statements, false).map(|(actions, _)| actions)
}

/// Executes statements using the legacy String-based error API.
pub fn evaluate(statements: &[Statement]) -> Result<Vec<GameAction>, String> {
    evaluate_with_runtime_errors(statements).map_err(|error| error.to_string())
}

fn consume_step(steps: &mut usize) -> Result<(), RuntimeError> {
    *steps += 1;

    if *steps > MAX_EXECUTION_STEPS {
        return Err("Execution stopped: maximum execution steps exceeded"
            .to_string()
            .into());
    }

    Ok(())
}

fn execute_statements(
    statements: &[Statement],
    variables: &mut HashMap<String, Value>,
    constants: &mut HashSet<String>,
    functions: &mut HashMap<String, Function>,
    actions: &mut Vec<GameAction>,
    snapshots: &mut Vec<RuntimeSnapshot>,
    collect_snapshots: bool,
    steps: &mut usize,
    call_depth: usize,
    scope: &ExecutionScope,
) -> Result<ExecutionFlow, RuntimeError> {
    for statement in statements {
        let location = statement_location(statement);
        let statement = unwrap_statement(statement);
        let action_start = actions.len();

        if let Err(error) = consume_step(steps) {
            return Err(error.with_location_if_missing(location.as_ref()).into());
        }

        let result = (|| -> Result<ExecutionFlow, RuntimeError> {
            match statement {
                Statement::Located { .. } => {
                    unreachable!("Statement wrapper should be unwrapped")
                }

                Statement::Import { module } => {
                    return Err(
                        format!("Module '{}' was not resolved before execution", module).into(),
                    );
                }

                Statement::Set { name, value, .. } => {
                    if constants.contains(name) {
                        return Err(format!(
                            "Cannot modify constant '{}'. Constants are immutable",
                            name
                        )
                        .into());
                    }

                    let result = evaluate_expression(
                        value,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let existed = variables.contains_key(name);
                    variables.insert(name.clone(), result.clone());

                    if existed {
                        actions.push(GameAction::VariableUpdated {
                            name: name.clone(),
                            value: result,
                        });
                    } else {
                        actions.push(GameAction::VariableCreated {
                            name: name.clone(),
                            value: result,
                        });
                    }
                }

                Statement::Const { name, value, .. } => {
                    if call_depth != 0 {
                        return Err("Constants can only be declared outside functions"
                            .to_string()
                            .into());
                    }

                    if constants.contains(name) || variables.contains_key(name) {
                        return Err(format!(
                            "Cannot declare constant '{}': the name is already in use",
                            name
                        )
                        .into());
                    }

                    let result = evaluate_expression(
                        value,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    variables.insert(name.clone(), result.clone());
                    constants.insert(name.clone());

                    actions.push(GameAction::VariableCreated {
                        name: name.clone(),
                        value: result,
                    });
                }

                Statement::SetIndex {
                    name, index, value, ..
                } => {
                    if constants.contains(name) {
                        return Err(
                            format!("Cannot modify array '{}': it is a constant", name).into()
                        );
                    }

                    let index_value = evaluate_expression(
                        index,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let index = match index_value {
                        Value::Number(number) if number >= 0 => number as usize,
                        Value::Number(_) => {
                            return Err("Array index cannot be negative".to_string().into());
                        }
                        _ => return Err("Array index must be a number".to_string().into()),
                    };

                    let result = evaluate_expression(
                        value,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let array = variables
                        .get_mut(name)
                        .ok_or_else(|| format!("Undefined variable: {}", name))?;

                    match array {
                        Value::Array(elements) => {
                            let length = elements.len();

                            let element = elements.get_mut(index).ok_or_else(|| {
                                format!(
                                    "Array index {} is out of bounds for '{}' with {} element(s)",
                                    index, name, length
                                )
                            })?;

                            *element = result;

                            actions.push(GameAction::VariableUpdated {
                                name: name.clone(),
                                value: array.clone(),
                            });
                        }
                        _ => {
                            return Err(format!("Variable '{}' is not an array", name).into());
                        }
                    }
                }

                Statement::Show(expression) => {
                    let value = evaluate_expression(
                        expression,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    actions.push(GameAction::Show { value });
                }

                Statement::Move {
                    direction,
                    distance,
                } => {
                    let direction_value = evaluate_expression(
                        direction,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let direction = match direction_value {
                        Value::String(value) => match value.as_str() {
                            "up" => Direction::Up,
                            "down" => Direction::Down,
                            "left" => Direction::Left,
                            "right" => Direction::Right,
                            _ => {
                                return Err(format!("Unknown movement direction: {}", value).into());
                            }
                        },
                        _ => {
                            return Err("Movement direction must be a direction name"
                                .to_string()
                                .into());
                        }
                    };

                    let distance_value = evaluate_expression(
                        distance,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let distance = match distance_value {
                        Value::Number(number) => number,
                        _ => {
                            return Err("Movement distance must be a number".to_string().into());
                        }
                    };

                    if distance < 0 {
                        return Err("Movement distance cannot be negative".to_string().into());
                    }

                    actions.push(GameAction::Move {
                        direction,
                        distance,
                    });
                }

                Statement::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let value = evaluate_expression(
                        condition,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let result = match value {
                        Value::Boolean(boolean) => boolean,
                        _ => {
                            return Err("If condition must be a Boolean value".to_string().into());
                        }
                    };

                    actions.push(GameAction::ConditionEvaluated { result });

                    let flow = if result {
                        execute_statements(
                            then_branch,
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?
                    } else {
                        execute_statements(
                            else_branch,
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?
                    };

                    if let ExecutionFlow::Return(value) = flow {
                        return Ok(ExecutionFlow::Return(value));
                    }
                }

                Statement::Repeat { count, body } => {
                    let value = evaluate_expression(
                        count,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    let count = match value {
                        Value::Number(number) => number,
                        _ => return Err("Repeat count must be a number".to_string().into()),
                    };

                    if count < 0 {
                        return Err("Repeat count cannot be negative".to_string().into());
                    }

                    actions.push(GameAction::LoopStarted { count });

                    for iteration in 1..=count {
                        actions.push(GameAction::LoopIteration {
                            iteration,
                            total: count,
                        });

                        if collect_snapshots {
                            capture_snapshot(
                                snapshots,
                                variables,
                                constants,
                                scope,
                                location.clone(),
                            );
                        }

                        let flow = execute_statements(
                            body,
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?;

                        if let ExecutionFlow::Return(value) = flow {
                            actions.push(GameAction::LoopEnded { completed: false });

                            return Ok(ExecutionFlow::Return(value));
                        }
                    }

                    actions.push(GameAction::LoopEnded { completed: true });
                }

                Statement::While { condition, body } => {
                    actions.push(GameAction::WhileStarted);

                    let mut iteration = 0;

                    loop {
                        consume_step(steps)?;

                        let value = evaluate_expression(
                            condition,
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?;

                        let result = match value {
                            Value::Boolean(boolean) => boolean,
                            _ => {
                                return Err("While condition must be a Boolean value"
                                    .to_string()
                                    .into());
                            }
                        };

                        if !result {
                            break;
                        }

                        iteration += 1;
                        actions.push(GameAction::WhileIteration { iteration });

                        if collect_snapshots {
                            capture_snapshot(
                                snapshots,
                                variables,
                                constants,
                                scope,
                                location.clone(),
                            );
                        }

                        let flow = execute_statements(
                            body,
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?;

                        if let ExecutionFlow::Return(value) = flow {
                            actions.push(GameAction::WhileEnded { completed: false });

                            return Ok(ExecutionFlow::Return(value));
                        }
                    }

                    actions.push(GameAction::WhileEnded { completed: true });
                }

                Statement::FunctionDefinition {
                    name,
                    parameters,
                    body,
                    ..
                } => {
                    if functions.contains_key(name) {
                        return Err(format!("Function '{}' is already defined", name).into());
                    }

                    functions.insert(
                        name.clone(),
                        Function {
                            parameters: parameters.clone(),
                            body: body.clone(),
                        },
                    );

                    actions.push(GameAction::FunctionDefined { name: name.clone() });
                }

                Statement::FunctionCall { name, arguments } => match name.as_str() {
                    "push" => {
                        if arguments.len() != 2 {
                            return Err("push() expects exactly 2 arguments: push(array, value)"
                                .to_string()
                                .into());
                        }

                        let array_name = match unwrap_expression(&arguments[0]) {
                            Expr::Variable(variable_name) => variable_name.clone(),
                            _ => {
                                return Err(
                                    "The first argument of push() must be an array variable".into(),
                                );
                            }
                        };

                        if constants.contains(&array_name) {
                            return Err(format!(
                                "Cannot modify array '{}': it is a constant",
                                array_name
                            )
                            .into());
                        }

                        let value = evaluate_expression(
                            &arguments[1],
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?;

                        let array = variables
                            .get_mut(&array_name)
                            .ok_or_else(|| format!("Undefined variable: {}", array_name))?;

                        match array {
                            Value::Array(elements) => {
                                elements.push(value);

                                actions.push(GameAction::VariableUpdated {
                                    name: array_name.clone(),
                                    value: array.clone(),
                                });
                            }
                            _ => {
                                return Err(
                                    format!("Variable '{}' is not an array", array_name).into()
                                );
                            }
                        }
                    }

                    "remove" => {
                        if arguments.len() != 2 {
                            return Err(
                                "remove() expects exactly 2 arguments: remove(array, index)".into(),
                            );
                        }

                        let array_name = match unwrap_expression(&arguments[0]) {
                            Expr::Variable(variable_name) => variable_name.clone(),
                            _ => {
                                return Err(
                                    "The first argument of remove() must be an array variable"
                                        .into(),
                                );
                            }
                        };

                        if constants.contains(&array_name) {
                            return Err(format!(
                                "Cannot modify array '{}': it is a constant",
                                array_name
                            )
                            .into());
                        }

                        let index_value = evaluate_expression(
                            &arguments[1],
                            variables,
                            constants,
                            functions,
                            actions,
                            snapshots,
                            collect_snapshots,
                            steps,
                            call_depth,
                            scope,
                        )?;

                        let index = match index_value {
                            Value::Number(number) if number >= 0 => number as usize,
                            Value::Number(_) => {
                                return Err("Array index cannot be negative".to_string().into());
                            }
                            _ => {
                                return Err("Array index must be a number".to_string().into());
                            }
                        };

                        let array = variables
                            .get_mut(&array_name)
                            .ok_or_else(|| format!("Undefined variable: {}", array_name))?;

                        match array {
                            Value::Array(elements) => {
                                if index >= elements.len() {
                                    return Err(
                                        format!(
                                            "Array index {} is out of bounds for '{}' with {} element(s)",
                                            index,
                                            array_name,
                                            elements.len()
                                        )
                                        .into(),
                                    );
                                }

                                elements.remove(index);

                                actions.push(GameAction::VariableUpdated {
                                    name: array_name.clone(),
                                    value: array.clone(),
                                });
                            }
                            _ => {
                                return Err(
                                    format!("Variable '{}' is not an array", array_name).into()
                                );
                            }
                        }
                    }

                    _ => {
                        execute_function_call(
                            name,
                            arguments,
                            variables,
                            constants,
                            functions,
                            FunctionCallContext {
                                actions,
                                snapshots,
                                collect_snapshots,
                                steps,
                                call_depth,
                                scope,
                            },
                        )?;
                    }
                },

                Statement::Return(expression) => {
                    if call_depth == 0 {
                        return Err("Return statement can only be used inside a function"
                            .to_string()
                            .into());
                    }

                    let value = evaluate_expression(
                        expression,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    return Ok(ExecutionFlow::Return(value));
                }
            }

            Ok(ExecutionFlow::Continue)
        })();

        attach_locations(actions, action_start, location.as_ref());

        let flow = match result {
            Ok(flow) => flow,
            Err(error) => {
                return Err(error.with_location_if_missing(location.as_ref()).into());
            }
        };

        if collect_snapshots {
            capture_snapshot(snapshots, variables, constants, scope, location);
        }

        match flow {
            ExecutionFlow::Continue => {}
            ExecutionFlow::Return(value) => {
                return Ok(ExecutionFlow::Return(value));
            }
        }
    }

    Ok(ExecutionFlow::Continue)
}

fn execute_function_call(
    name: &str,
    arguments: &[Expr],
    variables: &HashMap<String, Value>,
    constants: &mut HashSet<String>,
    functions: &mut HashMap<String, Function>,
    context: FunctionCallContext<'_>,
) -> Result<Option<Value>, RuntimeError> {
    let FunctionCallContext {
        actions,
        snapshots,
        collect_snapshots,
        steps,
        call_depth,
        scope,
    } = context;

    let function = functions
        .get(name)
        .cloned()
        .ok_or_else(|| format!("Function '{}' is not defined", name))?;

    if arguments.len() != function.parameters.len() {
        return Err(format!(
            "Function '{}' expects {} argument(s), but received {}",
            name,
            function.parameters.len(),
            arguments.len()
        )
        .into());
    }

    if call_depth >= MAX_CALL_DEPTH {
        return Err(format!(
            "Maximum function call depth exceeded while calling '{}'",
            name
        )
        .into());
    }

    let mut local_variables = variables.clone();

    for (parameter, argument) in function.parameters.iter().zip(arguments.iter()) {
        if constants.contains(parameter) {
            return Err(format!(
                "Function parameter '{}' cannot shadow a constant",
                parameter
            )
            .into());
        }

        let value = evaluate_expression(
            argument,
            variables,
            constants,
            functions,
            actions,
            snapshots,
            collect_snapshots,
            steps,
            call_depth,
            scope,
        )?;

        local_variables.insert(parameter.clone(), value);
    }

    actions.push(GameAction::FunctionCalled {
        name: name.to_string(),
    });

    let function_scope = ExecutionScope::Function {
        name: name.to_string(),
    };

    let flow = execute_statements(
        &function.body,
        &mut local_variables,
        constants,
        functions,
        actions,
        snapshots,
        collect_snapshots,
        steps,
        call_depth + 1,
        &function_scope,
    )?;

    let returned_value = match flow {
        ExecutionFlow::Continue => None,

        ExecutionFlow::Return(value) => {
            actions.push(GameAction::FunctionReturned {
                name: name.to_string(),
                value: value.clone(),
            });

            Some(value)
        }
    };

    actions.push(GameAction::FunctionEnded {
        name: name.to_string(),
    });

    Ok(returned_value)
}

fn evaluate_expression(
    expression: &Expr,
    variables: &HashMap<String, Value>,
    constants: &HashSet<String>,
    functions: &mut HashMap<String, Function>,
    actions: &mut Vec<GameAction>,
    snapshots: &mut Vec<RuntimeSnapshot>,
    collect_snapshots: bool,
    steps: &mut usize,
    call_depth: usize,
    scope: &ExecutionScope,
) -> Result<Value, RuntimeError> {
    match expression {
        Expr::Located {
            expression,
            location,
            ..
        } => evaluate_expression(
            expression,
            variables,
            constants,
            functions,
            actions,
            snapshots,
            collect_snapshots,
            steps,
            call_depth,
            scope,
        )
        .map_err(|error| error.with_location_if_missing(Some(location)).into()),

        Expr::Number(number) => Ok(Value::Number(*number)),

        Expr::String(string) => Ok(Value::String(string.clone())),

        Expr::Boolean(boolean) => Ok(Value::Boolean(*boolean)),

        Expr::Variable(name) => {
            if let Some(value) = variables.get(name) {
                return Ok(value.clone());
            }

            match name.as_str() {
                "up" | "down" | "left" | "right" => Ok(Value::String(name.clone())),
                _ => Err(format!("Undefined variable: {}", name).into()),
            }
        }

        Expr::Array(elements) => {
            let mut values = Vec::with_capacity(elements.len());

            for element in elements {
                values.push(evaluate_expression(
                    element,
                    variables,
                    constants,
                    functions,
                    actions,
                    snapshots,
                    collect_snapshots,
                    steps,
                    call_depth,
                    scope,
                )?);
            }

            Ok(Value::Array(values))
        }

        Expr::Index { array, index } => {
            let array_value = evaluate_expression(
                array,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let index_value = evaluate_expression(
                index,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let index = match index_value {
                Value::Number(number) if number >= 0 => number as usize,
                Value::Number(_) => {
                    return Err("Array index cannot be negative".to_string().into());
                }
                _ => return Err("Array index must be a number".to_string().into()),
            };

            match array_value {
                Value::Array(elements) => Ok(elements.get(index).cloned().ok_or_else(|| {
                    format!(
                        "Array index {} is out of bounds for an array with {} element(s)",
                        index,
                        elements.len()
                    )
                })?),
                _ => Err("Cannot use an index on a value that is not an array"
                    .to_string()
                    .into()),
            }
        }

        Expr::FunctionCall { name, arguments } => {
            if name == "length" {
                if arguments.len() != 1 {
                    return Err("length() expects exactly 1 argument: length(array)"
                        .to_string()
                        .into());
                }

                let value = evaluate_expression(
                    &arguments[0],
                    variables,
                    constants,
                    functions,
                    actions,
                    snapshots,
                    collect_snapshots,
                    steps,
                    call_depth,
                    scope,
                )?;

                match value {
                    Value::Array(elements) => {
                        let length = i64::try_from(elements.len())
                            .map_err(|_| RuntimeError::new("Array is too large"))?;

                        Ok(Value::Number(length))
                    }
                    _ => Err("length() requires an array".to_string().into()),
                }
            } else if name == "push" || name == "remove" {
                Err(format!(
                    "{}() is a statement operation and cannot be used as an expression",
                    name
                )
                .into())
            } else {
                let result = execute_function_call(
                    name,
                    arguments,
                    variables,
                    &mut constants.clone(),
                    functions,
                    FunctionCallContext {
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    },
                )?;

                Ok(result.ok_or_else(|| format!("Function '{}' did not return a value", name))?)
            }
        }

        Expr::Binary {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate_expression(
                left,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let right_value = evaluate_expression(
                right,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            match (left_value, right_value) {
                (Value::Number(a), Value::Number(b)) => {
                    let result = match operator {
                        Operator::Add => a.checked_add(b),
                        Operator::Subtract => a.checked_sub(b),
                        Operator::Multiply => a.checked_mul(b),
                        Operator::Divide => {
                            if b == 0 {
                                return Err("Division by zero".to_string().into());
                            }

                            a.checked_div(b)
                        }
                    };

                    Ok(result
                        .map(Value::Number)
                        .ok_or_else(|| "Arithmetic overflow".to_string())?)
                }
                _ => Err("Arithmetic operations require numbers".to_string().into()),
            }
        }

        Expr::Compare {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate_expression(
                left,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let right_value = evaluate_expression(
                right,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let result = match (&left_value, &right_value) {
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
                        return Err("Strings only support == and != comparisons"
                            .to_string()
                            .into());
                    }
                },

                (Value::Boolean(a), Value::Boolean(b)) => match operator {
                    Comparison::Equal => a == b,
                    Comparison::NotEqual => a != b,
                    _ => {
                        return Err("Booleans only support == and != comparisons"
                            .to_string()
                            .into());
                    }
                },

                _ => {
                    return Err("Cannot compare values of different types"
                        .to_string()
                        .into());
                }
            };

            Ok(Value::Boolean(result))
        }

        Expr::Logical {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate_expression(
                left,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            let left_boolean = match left_value {
                Value::Boolean(boolean) => boolean,
                _ => {
                    return Err("Logical operators require Boolean values"
                        .to_string()
                        .into());
                }
            };

            match (operator, left_boolean) {
                (LogicalOperator::And, false) => Ok(Value::Boolean(false)),
                (LogicalOperator::Or, true) => Ok(Value::Boolean(true)),

                _ => {
                    let right_value = evaluate_expression(
                        right,
                        variables,
                        constants,
                        functions,
                        actions,
                        snapshots,
                        collect_snapshots,
                        steps,
                        call_depth,
                        scope,
                    )?;

                    match right_value {
                        Value::Boolean(boolean) => Ok(Value::Boolean(boolean)),
                        _ => Err("Logical operators require Boolean values"
                            .to_string()
                            .into()),
                    }
                }
            }
        }

        Expr::Not(expression) => {
            let value = evaluate_expression(
                expression,
                variables,
                constants,
                functions,
                actions,
                snapshots,
                collect_snapshots,
                steps,
                call_depth,
                scope,
            )?;

            match value {
                Value::Boolean(boolean) => Ok(Value::Boolean(!boolean)),
                _ => Err("The 'not' operator requires a Boolean value"
                    .to_string()
                    .into()),
            }
        }
    }
}

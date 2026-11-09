use std::collections::HashMap;

use crate::parser::{Comparison, Direction, Expr, Operator, Statement};

const MAX_EXECUTION_STEPS: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(i64),
    String(String),
    Boolean(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum GameAction {
    Move { direction: Direction, distance: i64 },

    VariableCreated { name: String, value: Value },

    VariableUpdated { name: String, value: Value },

    Show { value: Value },

    ConditionEvaluated { result: bool },

    LoopStarted { count: i64 },

    LoopIteration { iteration: i64, total: i64 },

    LoopEnded,

    WhileStarted,

    WhileIteration { iteration: i64 },

    WhileEnded,
}

pub fn evaluate(statements: &[Statement]) -> Result<Vec<GameAction>, String> {
    let mut variables: HashMap<String, Value> = HashMap::new();
    let mut actions = Vec::new();
    let mut remaining_steps = MAX_EXECUTION_STEPS;

    execute_statements(
        statements,
        &mut variables,
        &mut actions,
        &mut remaining_steps,
    )?;

    Ok(actions)
}

fn consume_execution_step(remaining_steps: &mut usize) -> Result<(), String> {
    if *remaining_steps == 0 {
        return Err("Execution limit exceeded. Possible infinite loop detected.".to_string());
    }

    *remaining_steps -= 1;

    Ok(())
}

fn execute_statements(
    statements: &[Statement],
    variables: &mut HashMap<String, Value>,
    actions: &mut Vec<GameAction>,
    remaining_steps: &mut usize,
) -> Result<(), String> {
    for statement in statements {
        consume_execution_step(remaining_steps)?;

        match statement {
            Statement::Set { name, value } => {
                let result = evaluate_expression(value, variables)?;

                let action = if variables.contains_key(name) {
                    GameAction::VariableUpdated {
                        name: name.clone(),
                        value: result.clone(),
                    }
                } else {
                    GameAction::VariableCreated {
                        name: name.clone(),
                        value: result.clone(),
                    }
                };

                variables.insert(name.clone(), result);
                actions.push(action);
            }

            Statement::Show { value } => {
                let result = evaluate_expression(value, variables)?;

                actions.push(GameAction::Show { value: result });
            }

            Statement::Move {
                direction,
                distance,
            } => {
                let result = evaluate_expression(distance, variables)?;

                match result {
                    Value::Number(amount) if amount > 0 => {
                        actions.push(GameAction::Move {
                            direction: direction.clone(),
                            distance: amount,
                        });
                    }

                    Value::Number(_) => {
                        return Err("Movement distance must be greater than zero".to_string());
                    }

                    _ => {
                        return Err("Movement distance must be a number".to_string());
                    }
                }
            }

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let result = evaluate_expression(condition, variables)?;

                match result {
                    Value::Boolean(true) => {
                        actions.push(GameAction::ConditionEvaluated { result: true });

                        execute_statements(then_branch, variables, actions, remaining_steps)?;
                    }

                    Value::Boolean(false) => {
                        actions.push(GameAction::ConditionEvaluated { result: false });

                        execute_statements(else_branch, variables, actions, remaining_steps)?;
                    }

                    _ => {
                        return Err("An if condition must produce true or false".to_string());
                    }
                }
            }

            Statement::Repeat { count, body } => {
                let result = evaluate_expression(count, variables)?;

                let total = match result {
                    Value::Number(amount) if amount >= 0 => amount,

                    Value::Number(_) => {
                        return Err("Repeat count cannot be negative".to_string());
                    }

                    _ => {
                        return Err("Repeat count must be a number".to_string());
                    }
                };

                if total > 10_000 {
                    return Err("Repeat count cannot exceed 10000".to_string());
                }

                actions.push(GameAction::LoopStarted { count: total });

                for iteration in 1..=total {
                    consume_execution_step(remaining_steps)?;

                    actions.push(GameAction::LoopIteration { iteration, total });

                    execute_statements(body, variables, actions, remaining_steps)?;
                }

                actions.push(GameAction::LoopEnded);
            }

            Statement::While { condition, body } => {
                actions.push(GameAction::WhileStarted);

                let mut iteration = 0_i64;

                loop {
                    consume_execution_step(remaining_steps)?;

                    let result = evaluate_expression(condition, variables)?;

                    match result {
                        Value::Boolean(true) => {
                            iteration += 1;

                            actions.push(GameAction::WhileIteration { iteration });

                            execute_statements(body, variables, actions, remaining_steps)?;
                        }

                        Value::Boolean(false) => {
                            break;
                        }

                        _ => {
                            return Err("A while condition must produce true or false".to_string());
                        }
                    }
                }

                actions.push(GameAction::WhileEnded);
            }
        }
    }

    Ok(())
}

fn evaluate_expression(
    expression: &Expr,
    variables: &HashMap<String, Value>,
) -> Result<Value, String> {
    match expression {
        Expr::Number(number) => Ok(Value::Number(*number)),

        Expr::String(text) => Ok(Value::String(text.clone())),

        Expr::Variable(name) => variables
            .get(name)
            .cloned()
            .ok_or_else(|| format!("Unknown variable '{}'", name)),

        Expr::Binary {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate_expression(left, variables)?;
            let right_value = evaluate_expression(right, variables)?;

            match (left_value, right_value) {
                (Value::Number(a), Value::Number(b)) => {
                    let result = match operator {
                        Operator::Add => a.checked_add(b),
                        Operator::Subtract => a.checked_sub(b),
                        Operator::Multiply => a.checked_mul(b),
                        Operator::Divide => {
                            if b == 0 {
                                return Err("Cannot divide by zero".to_string());
                            }

                            a.checked_div(b)
                        }
                    };

                    result
                        .map(Value::Number)
                        .ok_or_else(|| "Arithmetic overflow".to_string())
                }

                _ => Err("Arithmetic operations require numbers".to_string()),
            }
        }

        Expr::Compare {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate_expression(left, variables)?;
            let right_value = evaluate_expression(right, variables)?;

            let result = match (left_value, right_value) {
                (Value::Number(a), Value::Number(b)) => match operator {
                    Comparison::Equal => a == b,
                    Comparison::NotEqual => a != b,
                    Comparison::Less => a < b,
                    Comparison::LessEqual => a <= b,
                    Comparison::Greater => a > b,
                    Comparison::GreaterEqual => a >= b,
                },

                (Value::String(a), Value::String(b)) => match operator {
                    Comparison::Equal => a == b,
                    Comparison::NotEqual => a != b,
                    _ => {
                        return Err("Strings only support == and != comparisons".to_string());
                    }
                },

                _ => {
                    return Err("Cannot compare values of different types".to_string());
                }
            };

            Ok(Value::Boolean(result))
        }
    }
}

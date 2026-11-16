use std::collections::HashMap;

use crate::evaluator::{RuntimeError, Value};
use crate::lexer::SourceLocation;
use crate::parser::{Comparison, Expr, LogicalOperator, Operator};

#[derive(Debug, Clone, PartialEq)]
pub enum ExpressionProgress {
    Complete(Value),
    Call {
        name: String,
        arguments: Vec<Value>,
        location: Option<SourceLocation>,
    },
}

#[derive(Debug, Clone)]
enum Operation {
    Evaluate(Expr),
    BuildArray(usize),
    Index,
    Binary(Operator),
    Compare(Comparison),
    LogicalLeft {
        operator: LogicalOperator,
        right: Expr,
    },
    LogicalRight,
    Not,
    Call {
        name: String,
        argument_count: usize,
    },
    RestoreLocation(Option<SourceLocation>),
}

#[derive(Debug, Clone)]
pub struct ExpressionMachine {
    operations: Vec<Operation>,
    values: Vec<Value>,
    variables: HashMap<String, Value>,
    inherited_location: Option<SourceLocation>,
    waiting_for_call: bool,
}

impl ExpressionMachine {
    pub fn new(
        expression: &Expr,
        variables: HashMap<String, Value>,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            operations: vec![Operation::Evaluate(expression.clone())],
            values: Vec::new(),
            variables,
            inherited_location: location,
            waiting_for_call: false,
        }
    }

    pub fn resume_with_value(&mut self, value: Value) -> Result<(), RuntimeError> {
        if !self.waiting_for_call {
            return Err(self
                .error("Cannot resume expression because it is not waiting for a function call."));
        }

        self.waiting_for_call = false;
        self.values.push(value);
        Ok(())
    }

    pub fn advance(&mut self) -> Result<ExpressionProgress, RuntimeError> {
        loop {
            let Some(operation) = self.operations.pop() else {
                if self.values.len() != 1 {
                    return Err(
                        self.error("Expression evaluation produced an invalid number of values.")
                    );
                }

                return Ok(ExpressionProgress::Complete(
                    self.values.pop().expect("one value was checked"),
                ));
            };

            match operation {
                Operation::Evaluate(expression) => {
                    self.evaluate_node(expression)?;
                }

                Operation::BuildArray(count) => {
                    if self.values.len() < count {
                        return Err(self.error("Invalid array expression."));
                    }

                    let start = self.values.len() - count;
                    let elements: Vec<Value> = self.values.drain(start..).collect();
                    self.values.push(Value::Array(elements));
                }

                Operation::Index => {
                    let index = self.pop_value()?;
                    let array = self.pop_value()?;

                    let Value::Array(elements) = array else {
                        return Err(self.error("Cannot index a value that is not an array."));
                    };

                    let Value::Number(index) = index else {
                        return Err(self.error("Array index must be a number."));
                    };

                    let index = usize::try_from(index)
                        .map_err(|_| self.error("Array index cannot be negative."))?;

                    let value = elements.get(index).cloned().ok_or_else(|| {
                        self.error(format!("Array index {} is out of bounds.", index))
                    })?;

                    self.values.push(value);
                }

                Operation::Binary(operator) => {
                    let right = self.pop_value()?;
                    let left = self.pop_value()?;

                    let (Value::Number(left), Value::Number(right)) = (left, right) else {
                        return Err(self.error("Arithmetic operations require numbers."));
                    };

                    let result = match operator {
                        Operator::Add => left.checked_add(right),
                        Operator::Subtract => left.checked_sub(right),
                        Operator::Multiply => left.checked_mul(right),
                        Operator::Divide => {
                            if right == 0 {
                                return Err(self.error("Division by zero"));
                            }

                            left.checked_div(right)
                        }
                    };

                    let result = result.ok_or_else(|| self.error("Arithmetic overflow"))?;

                    self.values.push(Value::Number(result));
                }

                Operation::Compare(operator) => {
                    let right = self.pop_value()?;
                    let left = self.pop_value()?;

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
                                return Err(
                                    self.error("Strings only support equality comparisons.")
                                );
                            }
                        },

                        (Value::Boolean(a), Value::Boolean(b)) => match operator {
                            Comparison::Equal => a == b,
                            Comparison::NotEqual => a != b,
                            _ => {
                                return Err(
                                    self.error("Booleans only support equality comparisons.")
                                );
                            }
                        },

                        _ => {
                            return Err(self.error("Cannot compare values of different types."));
                        }
                    };

                    self.values.push(Value::Boolean(result));
                }

                Operation::LogicalLeft { operator, right } => {
                    let left = self.pop_boolean()?;

                    match operator {
                        LogicalOperator::And if !left => {
                            self.values.push(Value::Boolean(false));
                        }
                        LogicalOperator::Or if left => {
                            self.values.push(Value::Boolean(true));
                        }
                        _ => {
                            self.operations.push(Operation::LogicalRight);
                            self.operations.push(Operation::Evaluate(right));
                        }
                    }
                }

                Operation::LogicalRight => {
                    let right = self.pop_boolean()?;
                    self.values.push(Value::Boolean(right));
                }

                Operation::Not => {
                    let value = self.pop_boolean()?;
                    self.values.push(Value::Boolean(!value));
                }

                Operation::Call {
                    name,
                    argument_count,
                } => {
                    if self.values.len() < argument_count {
                        return Err(self.error("Invalid function call expression."));
                    }

                    let start = self.values.len() - argument_count;
                    let arguments: Vec<Value> = self.values.drain(start..).collect();

                    if name == "length" {
                        if argument_count != 1 {
                            return Err(self.error("length() expects exactly 1 argument."));
                        }

                        let value = arguments
                            .into_iter()
                            .next()
                            .expect("one argument was checked");

                        let Value::Array(values) = value else {
                            return Err(self.error("length() expects an array."));
                        };

                        let length = i64::try_from(values.len())
                            .map_err(|_| self.error("Array is too large."))?;

                        self.values.push(Value::Number(length));
                    } else {
                        self.waiting_for_call = true;

                        return Ok(ExpressionProgress::Call {
                            name,
                            arguments,
                            location: self.inherited_location.clone(),
                        });
                    }
                }

                Operation::RestoreLocation(previous) => {
                    self.inherited_location = previous;
                }
            }
        }
    }

    fn evaluate_node(&mut self, expression: Expr) -> Result<(), RuntimeError> {
        match expression {
            Expr::Number(value) => self.values.push(Value::Number(value)),

            Expr::String(value) => self.values.push(Value::String(value)),

            Expr::Boolean(value) => self.values.push(Value::Boolean(value)),

            Expr::Variable(name) => {
                let value = self
                    .variables
                    .get(&name)
                    .cloned()
                    .or_else(|| match name.as_str() {
                        "up" | "down" | "left" | "right" => Some(Value::String(name.clone())),
                        _ => None,
                    })
                    .ok_or_else(|| self.error(format!("Undefined variable: '{}'.", name)))?;

                self.values.push(value);
            }

            Expr::Array(elements) => {
                let count = elements.len();
                self.operations.push(Operation::BuildArray(count));

                for element in elements.into_iter().rev() {
                    self.operations.push(Operation::Evaluate(element));
                }
            }

            Expr::Index { array, index } => {
                self.operations.push(Operation::Index);
                self.operations.push(Operation::Evaluate(*index));
                self.operations.push(Operation::Evaluate(*array));
            }

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                self.operations.push(Operation::Binary(operator));
                self.operations.push(Operation::Evaluate(*right));
                self.operations.push(Operation::Evaluate(*left));
            }

            Expr::Compare {
                left,
                operator,
                right,
            } => {
                self.operations.push(Operation::Compare(operator));
                self.operations.push(Operation::Evaluate(*right));
                self.operations.push(Operation::Evaluate(*left));
            }

            Expr::Logical {
                left,
                operator,
                right,
            } => {
                self.operations.push(Operation::LogicalLeft {
                    operator,
                    right: *right,
                });
                self.operations.push(Operation::Evaluate(*left));
            }

            Expr::Not(expression) => {
                self.operations.push(Operation::Not);
                self.operations.push(Operation::Evaluate(*expression));
            }

            Expr::FunctionCall { name, arguments } => {
                let count = arguments.len();

                self.operations.push(Operation::Call {
                    name,
                    argument_count: count,
                });

                for argument in arguments.into_iter().rev() {
                    self.operations.push(Operation::Evaluate(argument));
                }
            }

            Expr::Located {
                expression,
                location,
                ..
            } => {
                let previous = self.inherited_location.replace(location);
                self.operations.push(Operation::RestoreLocation(previous));
                self.operations.push(Operation::Evaluate(*expression));
            }
        }

        Ok(())
    }

    fn pop_value(&mut self) -> Result<Value, RuntimeError> {
        self.values
            .pop()
            .ok_or_else(|| self.error("Invalid expression evaluation state."))
    }

    fn pop_boolean(&mut self) -> Result<bool, RuntimeError> {
        match self.pop_value()? {
            Value::Boolean(value) => Ok(value),
            _ => Err(self.error("Logical operations require boolean values.")),
        }
    }

    fn error(&self, message: impl Into<String>) -> RuntimeError {
        RuntimeError::new(message).with_location_if_missing(self.inherited_location.as_ref())
    }
}

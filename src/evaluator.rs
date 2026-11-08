use crate::parser::{Expr, Operator};

pub fn evaluate(expression: &Expr) -> Result<i64, String> {
    match expression {
        // If the node is a number, return its value.
        Expr::Number(value) => Ok(*value),

        // If the node is a binary expression,
        // evaluate both sides first.
        Expr::Binary {
            left,
            operator,
            right,
        } => {
            let left_value = evaluate(left)?;
            let right_value = evaluate(right)?;

            // Perform the operation.
            match operator {
                Operator::Add => left_value
                    .checked_add(right_value)
                    .ok_or("Addition overflow".to_string()),

                Operator::Subtract => left_value
                    .checked_sub(right_value)
                    .ok_or("Subtraction overflow".to_string()),

                Operator::Multiply => left_value
                    .checked_mul(right_value)
                    .ok_or("Multiplication overflow".to_string()),

                Operator::Divide => {
                    if right_value == 0 {
                        return Err("Cannot divide by zero".to_string());
                    }

                    left_value
                        .checked_div(right_value)
                        .ok_or("Division overflow".to_string())
                }
            }
        }
    }
}

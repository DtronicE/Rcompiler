mod evaluator;
mod lexer;
mod parser;

use evaluator::{GameAction, evaluate};
use lexer::tokenize;
use parser::parse;

const SEMA_PROGRAM: &str = r#"
// Welcome to Sema!
// This program tests our comment system.

/c
    SEMA MAZE CHALLENGE
    The character will move through the maze.
    Comments should never be executed.
c/

set(score, 20) // Starting score
set(bonus, 25)
set(total, score + bonus)

show("Welcome to Sema!")
show(total)

// Test conditions
if (score > 50)
    show("You win!")
else
    show("Try again!")
end

// Test repeat loops
repeat(2)
    move(left, 1)
end

// Test while loops
set(steps, 0)

while (steps < 4)
    move(right, 1)
    set(steps, steps + 1)
end

show("Maze section completed!")
move(up, 2)
"#;

fn main() {
    println!("========== SEMA PROGRAM ==========\n");
    println!("{}", SEMA_PROGRAM);

    println!("\n========== EXECUTION ==========");

    let tokens = match tokenize(SEMA_PROGRAM) {
        Ok(tokens) => tokens,
        Err(error) => {
            eprintln!("Lexer error: {}", error);
            return;
        }
    };

    let statements = match parse(&tokens) {
        Ok(statements) => statements,
        Err(error) => {
            eprintln!("Parser error: {}", error);
            return;
        }
    };

    let actions = match evaluate(&statements) {
        Ok(actions) => actions,
        Err(error) => {
            eprintln!("Execution error: {}", error);
            return;
        }
    };

    for action in actions {
        match action {
            GameAction::VariableCreated { name, value } => {
                println!("Created variable: {} = {:?}", name, value);
            }
            GameAction::VariableUpdated { name, value } => {
                println!("Updated variable: {} = {:?}", name, value);
            }
            GameAction::Show { value } => {
                println!("Output: {:?}", value);
            }
            GameAction::ConditionEvaluated { result } => {
                println!("Condition evaluated: {}", result);
            }
            GameAction::Move {
                direction,
                distance,
            } => {
                println!("Character moves {:?} by {} tiles", direction, distance);
            }
            GameAction::LoopStarted { count } => {
                println!("Loop started: {} repetitions", count);
            }
            GameAction::LoopIteration { iteration, total } => {
                println!("Loop iteration: {} of {}", iteration, total);
            }
            GameAction::LoopEnded => {
                println!("Loop ended");
            }
            GameAction::WhileStarted => {
                println!("While loop started");
            }
            GameAction::WhileIteration { iteration } => {
                println!("While iteration: {}", iteration);
            }
            GameAction::WhileEnded => {
                println!("While loop ended");
            }
        }
    }

    println!("\nSema program executed successfully!");
}

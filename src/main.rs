mod diagnostics;
mod evaluator;
mod lexer;
mod parser;
mod semantic;

use evaluator::{GameAction, evaluate};
use parser::Parser;
use semantic::analyze;

fn print_action(action: &GameAction, index: usize) {
    let (action, location) = match action {
        GameAction::Located { action, location } => (action.as_ref(), Some(location)),
        other => (other, None),
    };

    print!("{:03} | ", index);

    match action {
        GameAction::Located { .. } => {
            print!("NESTED LOCATION EVENT");
        }

        GameAction::VariableCreated { name, value } => {
            print!("VARIABLE CREATED | {} = {:?}", name, value);
        }

        GameAction::VariableUpdated { name, value } => {
            print!("VARIABLE UPDATED | {} = {:?}", name, value);
        }

        GameAction::Show { value } => {
            print!("SHOW | {:?}", value);
        }

        GameAction::ConditionEvaluated { result } => {
            print!("CONDITION EVALUATED | {}", result);
        }

        GameAction::Move {
            direction,
            distance,
        } => {
            print!("PLAYER MOVES | {:?} by {}", direction, distance);
        }

        GameAction::LoopStarted { count } => {
            print!("LOOP STARTED | {} repetitions", count);
        }

        GameAction::LoopIteration { iteration, total } => {
            print!("LOOP ITERATION | {} of {}", iteration, total);
        }

        GameAction::LoopEnded { completed } => {
            print!("LOOP ENDED | completed: {}", completed);
        }

        GameAction::WhileStarted => {
            print!("WHILE LOOP STARTED");
        }

        GameAction::WhileIteration { iteration } => {
            print!("WHILE ITERATION | {}", iteration);
        }

        GameAction::WhileEnded { completed } => {
            print!("WHILE LOOP ENDED | completed: {}", completed);
        }

        GameAction::FunctionDefined { name } => {
            print!("FUNCTION DEFINED | {}", name);
        }

        GameAction::FunctionCalled { name } => {
            print!("FUNCTION CALLED | {}", name);
        }

        GameAction::FunctionReturned { name, value } => {
            print!("FUNCTION RETURNED | {} = {:?}", name, value);
        }

        GameAction::FunctionEnded { name } => {
            print!("FUNCTION ENDED | {}", name);
        }
    }

    if let Some(location) = location {
        println!(" | LINE {} | COLUMN {}", location.line, location.column);
    } else {
        println!();
    }
}

fn main() {
    let source = r#"
        show("Welcome to the Sema final test!")

        const(MAX_SCORE, 100)

        set(score, 20)
        set(lives, 3)
        set(has_key, true)

        set(inventory, ["key", "map"])
        push(inventory, "treasure")

        show(inventory)
        show(length(inventory))

        set(score, score + 30)

        if (has_key and score > 40)
            show("You unlocked the next level!")
            move(right, 3)
        else
            show("Keep exploring!")
        end

        repeat(2)
            move(up, 1)
        end

        define(add, a, b)
            return(a + b)
        end

        set(bonus, add(10, 20))
        show(bonus)

        set(final_score, score + bonus)
        show(final_score)

        show("Sema final test completed!")
    "#;

    println!("========== SEMA ADVENTURE ==========\n");
    println!("{}", source);

    let tokens = match lexer::tokenize(source) {
        Ok(tokens) => tokens,
        Err(error) => {
            println!("\n========== LEXER ERROR ==========");
            println!("{}", error);
            return;
        }
    };

    let mut parser = Parser::new(&tokens);

    let statements = match parser.parse() {
        Ok(statements) => statements,
        Err(error) => {
            println!("\n========== PARSER ERROR ==========");
            println!("{}", error);
            return;
        }
    };

    println!("\n========== SEMANTIC ANALYSIS ==========");

    match analyze(&statements) {
        Ok(()) => {
            println!("Semantic analysis successful!");
            println!("No semantic errors found.");
        }

        Err(errors) => {
            println!("Semantic analysis failed!");
            println!("Found {} semantic error(s):\n", errors.len());

            for (index, error) in errors.iter().enumerate() {
                println!("BUG {:03} | {}", index + 1, error.code);
                println!("CATEGORY   | {}", error.category);
                println!("TYPE       | {:?}", error.kind);

                match &error.location {
                    Some(location) => {
                        println!(
                            "LOCATION   | Line {}, Column {}",
                            location.line, location.column
                        );
                    }
                    None => println!("LOCATION   | Unknown"),
                }

                println!("PROBLEM    | {}", error.message);
                println!("SUGGESTION | {}", error.suggestion);
                println!();
            }

            println!("Execution stopped because of semantic errors.");
            return;
        }
    }

    println!("\n========== EXECUTION EVENTS ==========\n");

    match evaluate(&statements) {
        Ok(actions) => {
            for (index, action) in actions.iter().enumerate() {
                print_action(action, index + 1);
            }

            println!("\n========== EXECUTION COMPLETED ==========");
            println!("Total events: {}", actions.len());
        }

        Err(error) => {
            println!("\n========== EXECUTION ERROR ==========");
            println!("{}", error);
        }
    }
}

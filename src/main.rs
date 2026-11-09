mod evaluator;
mod lexer;
mod parser;

use evaluator::{GameAction, evaluate};
use parser::Parser;

fn main() {
    let source = r#"
        // =====================================
        // SEMA ADVENTURE: THE TREASURE QUEST
        // =====================================

        show("Welcome to Sema Adventure!")

        const(MAX_SCORE, 100)
        const(STARTING_LIVES, 3)
        const(TREASURE_MAP, [10, 20, 30])

        set(score, 50)
        set(lives, STARTING_LIVES)
        set(has_key, true)

        show("Your adventure begins!")

        // Explore the environment
        move(right, 3)
        move(up, 2)

        // Collect treasure
        set(score, score + TREASURE_MAP[0])
        show(score)

        // Check the player's progress
        if (has_key and score < MAX_SCORE)
            show("You found the key and can continue!")
            move(right, 2)
        else
            show("You cannot continue yet!")
        end

        // Explore multiple locations
        repeat(3)
            move(up, 1)
            show("Exploring...")
        end

        // Manage the player's inventory
        set(inventory, ["key", "map"])
        push(inventory, "treasure")
        show(inventory)

        // Calculate the final score
        define(double_score, amount)
            return(amount * 2)
        end

        set(final_score, double_score(score))
        show(final_score)

        show("Treasure quest completed!")
    "#;

    println!("========== SEMA ADVENTURE ==========\n");
    println!("{}", source);
    println!("\n========== EXECUTION EVENTS ==========\n");

    let tokens = match lexer::tokenize(source) {
        Ok(tokens) => tokens,
        Err(error) => {
            println!("Lexer error: {}", error);
            return;
        }
    };

    let mut parser = Parser::new(&tokens);

    let statements = match parser.parse() {
        Ok(statements) => statements,
        Err(error) => {
            println!("Parser error: {}", error);
            return;
        }
    };

    match evaluate(&statements) {
        Ok(actions) => {
            for (index, action) in actions.iter().enumerate() {
                print!("{:03} | ", index + 1);

                match action {
                    GameAction::VariableCreated { name, value } => {
                        println!("VARIABLE CREATED | {} = {:?}", name, value);
                    }

                    GameAction::VariableUpdated { name, value } => {
                        println!("VARIABLE UPDATED | {} = {:?}", name, value);
                    }

                    GameAction::Show { value } => {
                        println!("SHOW | {:?}", value);
                    }

                    GameAction::ConditionEvaluated { result } => {
                        println!("CONDITION EVALUATED | {}", result);
                    }

                    GameAction::Move {
                        direction,
                        distance,
                    } => {
                        println!("PLAYER MOVES | {:?} by {}", direction, distance);
                    }

                    GameAction::LoopStarted { count } => {
                        println!("LOOP STARTED | {} repetitions", count);
                    }

                    GameAction::LoopIteration { iteration, total } => {
                        println!("LOOP ITERATION | {} of {}", iteration, total);
                    }

                    GameAction::LoopEnded { completed } => {
                        println!("LOOP ENDED | completed: {}", completed);
                    }

                    GameAction::WhileStarted => {
                        println!("WHILE LOOP STARTED");
                    }

                    GameAction::WhileIteration { iteration } => {
                        println!("WHILE ITERATION | {}", iteration);
                    }

                    GameAction::WhileEnded { completed } => {
                        println!("WHILE LOOP ENDED | completed: {}", completed);
                    }

                    GameAction::FunctionDefined { name } => {
                        println!("FUNCTION DEFINED | {}", name);
                    }

                    GameAction::FunctionCalled { name } => {
                        println!("FUNCTION CALLED | {}", name);
                    }

                    GameAction::FunctionReturned { name, value } => {
                        println!("FUNCTION RETURNED | {} = {:?}", name, value);
                    }

                    GameAction::FunctionEnded { name } => {
                        println!("FUNCTION ENDED | {}", name);
                    }
                }
            }

            println!("\n========== EXECUTION COMPLETED ==========");
            println!("Total events: {}", actions.len());
        }

        Err(error) => {
            println!("Execution error: {}", error);
        }
    }
}

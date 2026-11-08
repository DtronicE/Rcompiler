mod evaluator;
mod lexer;
mod parser;

use evaluator::evaluate;
use lexer::tokenize;
use parser::Parser;

fn main() {
    let source = "10 + 20 * 5";

    println!("Source code: {}", source);

    // Stage 1: Lexical analysis
    let tokens = match tokenize(source) {
        Ok(tokens) => tokens,
        Err(error) => {
            println!("Lexer error: {}", error);
            return;
        }
    };

    // Stage 2: Parsing
    let mut parser = Parser::new(tokens);

    let ast = match parser.parse() {
        Ok(ast) => ast,
        Err(error) => {
            println!("Parser error: {}", error);
            return;
        }
    };

    println!("\nAST:");
    println!("{:#?}", ast);

    // Stage 3: Evaluation
    match evaluate(&ast) {
        Ok(result) => {
            println!("\nResult: {}", result);
        }

        Err(error) => {
            println!("\nEvaluation error: {}", error);
        }
    }
}

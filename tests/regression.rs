use rcompiler::evaluator::evaluate;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should successfully tokenize the program");

    let mut parser = Parser::new(&tokens);

    let statements = parser
        .parse()
        .expect("Parser should successfully parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

#[test]
fn normal_program_executes_successfully() {
    let source = r#"
        set(score, 20)
        set(lives, 3)
        set(has_key, true)

        set(inventory, ["key", "map"])
        push(inventory, "treasure")

        set(score, score + 30)

        if (has_key and score > 40)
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
    "#;

    let statements = prepare(source);
    let actions = evaluate(&statements).expect("Valid program should execute successfully");

    assert!(!actions.is_empty());
}

#[test]
fn division_by_zero_reports_runtime_error() {
    let source = r#"
        set(score, 100)
        set(result, score / 0)
        show(result)
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Division by zero should fail");

    assert!(error.contains("RUN001"));
    assert!(error.contains("Division by zero"));
    assert!(error.contains("Line 3"));
}

#[test]
fn array_index_out_of_bounds_reports_runtime_error() {
    let source = r#"
        set(scores, [10, 20, 30])
        show(scores[5])
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Invalid array index should fail");

    assert!(error.contains("RUN001"));
    assert!(error.contains("out of bounds"));
    assert!(error.contains("Line 3"));
}

#[test]
fn invalid_array_removal_reports_runtime_error() {
    let source = r#"
        set(inventory, ["key", "map"])
        remove(inventory, 5)
        show(inventory)
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Invalid removal index should fail");

    assert!(error.contains("RUN001"));
    assert!(error.contains("out of bounds"));
    assert!(error.contains("Line 3"));
}

#[test]
fn function_runtime_error_preserves_original_location() {
    let source = r#"
        define(calculate)
            set(result, 100 / 0)
            return(result)
        end

        set(answer, calculate())
        show(answer)
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Function division by zero should fail");

    assert!(error.contains("RUN001"));
    assert!(error.contains("Division by zero"));
    assert!(error.contains("Line 3"));
}

#[test]
fn loop_runtime_error_preserves_original_location() {
    let source = r#"
        set(count, 0)

        repeat(3)
            set(count, count + 1)
            set(result, 50 / (count - 2))
        end

        show(count)
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Division by zero inside loop should fail");

    assert!(error.contains("RUN001"));
    assert!(error.contains("Division by zero"));
    assert!(error.contains("Line 6"));
}

#[test]
fn multiline_expression_error_reports_expression_location() {
    let source = r#"
        set(result,
            100 / 0
        )
    "#;

    let statements = prepare(source);
    let error = evaluate(&statements).expect_err("Division by zero should fail");

    println!("ACTUAL ERROR:\n{}", error);
    assert!(error.contains("RUN001"));
    assert!(error.contains("Division by zero"));
    assert!(error.contains("Line 3"));
}

use rcompiler::evaluator::evaluate;
use rcompiler::lexer::tokenize;
use rcompiler::parser::Parser;

fn run_source(source: &str) -> Result<(), String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse()?;
    evaluate(&statements).map(|_| ())
}

#[test]
fn infinite_while_loop_is_stopped() {
    let source = r#"
set(count, 0)

while (true)
    set(count, count + 1)
end
"#;

    assert!(run_source(source).is_err());
}

#[test]
fn excessive_function_recursion_is_stopped() {
    let source = r#"
define(loop_forever)
    loop_forever()
end

loop_forever()
"#;

    assert!(run_source(source).is_err());
}

#[test]
fn normal_loop_completes_successfully() {
    let source = r#"
set(count, 0)

repeat(5)
    set(count, count + 1)
end

show(count)
"#;

    assert!(run_source(source).is_ok());
}

#[test]
fn normal_function_call_completes_successfully() {
    let source = r#"
define(greet)
    show("Hello from Sema!")
end

greet()
"#;

    assert!(run_source(source).is_ok());
}



# Sema — A Language for Learning Through Play

**Sema** is a beginner-friendly programming language designed to make learning programming simple, intuitive, and enjoyable.

Instead of learning through abstract instructions alone, Sema aims to let learners write code, see what happens, experiment with ideas, solve problems, and understand programming through interaction.

Sema is being developed with a long-term vision of powering interactive educational games where players learn programming by writing instructions, solving challenges, and exploring visual worlds.

---

## About RCompiler

**RCompiler** is the compiler and execution engine for the Sema programming language.

Built with **Rust**, RCompiler processes Sema source code, checks its correctness, and evaluates valid programs.

Its architecture separates language processing from visual presentation. This allows different games, simulations, and educational applications to use the same language engine without depending on a particular graphics framework.

RCompiler is responsible for understanding and executing Sema programs. An external application can consume its execution events and decide how to represent them visually.

## Project Vision

Sema aims to make programming concepts visible, understandable, and interactive.

For example, a learner can write:

```sema
set score to 100
show(score)

if score > 50 {
    show("Great job!")
}

move(right, 3)
```

In an educational game, these instructions could display a message, update a score, or move a character through a game world.

The goal is to connect the instructions learners write with meaningful actions they can observe.

Possible learning experiences include:

- **Variables:** Representing information through interactive objects.
- **Booleans:** Using visual switches to represent true and false.
- **Output:** Displaying messages and feedback.
- **Movement:** Controlling characters through programming instructions.
- **Conditions:** Making decisions that affect the game world.
- **Loops:** Repeating actions to solve challenges.
- **Functions:** Creating reusable instructions.
- **Errors:** Learning from mistakes through understandable feedback.

These experiences represent the broader vision for the Sema ecosystem.

---

## Language Design

Sema is designed around readable and consistent syntax.

Its main design principles are:

- Beginner-friendly instructions.
- Predictable language behavior.
- Clear syntax and programming rules.
- Helpful diagnostics with source locations.
- Fundamental programming concepts without unnecessary complexity.
- A foundation that can support more advanced programming features over time.

Sema uses instruction-oriented syntax.

For example:

```sema
set name to "Sema"
show(name)
move(right, 3)
```

---

## Current Language Features

RCompiler currently supports the following Sema language features.

### 1. Variables and Constants

Variables can be created and updated using `set`.

Constants are declared using `const`.

```sema
set score to 100
set player_name to "Alex"

const MAX_SCORE = 500

show(score)
show(MAX_SCORE)
```

Constants cannot be modified after declaration.

### 2. Data Types

Sema currently supports:

- Numbers
- Strings
- Booleans
- Arrays

Examples:

```sema
set score to 100
set player_name to "Alex"
set has_key to true
set inventory to ["key", "map"]
```

### 3. Arithmetic Operations

```sema
set total to 10 + 20
set difference to 30 - 10
set product to 5 * 4
set quotient to 20 / 2
```

Supported arithmetic operators include:

- `+`
- `-`
- `*`
- `/`

### 4. Comparisons and Logical Operators

Sema supports comparison operators:

- `==`
- `!=`
- `<`
- `>`
- `<=`
- `>=`

Logical operators:

- `and`
- `or`
- `not`

Example:

```sema
set score to 100
set has_key to true

if score >= 50 and has_key {
    show("You can continue!")
}
```

### 5. Conditional Statements

Use `if` and `else` to control program flow.

```sema
set score to 75

if score > 50 {
    show("You passed!")
} else {
    show("Try again!")
}
```

### 6. Loops

**Repeat loops**

Execute a block a specified number of times.

```sema
repeat 4 {
    move(right, 1)
}
```

**While loops**

Continue executing while a condition remains true.

```sema
set count to 0

while count < 5 {
    set count to count + 1
}
```

Execution safeguards help prevent loops from running indefinitely.

### 7. Movement

Sema includes movement instructions designed for interactive environments.

```sema
move(up, 2)
move(right, 4)
move(down, 1)
move(left, 3)
```

The evaluator represents movement through structured execution events. A game engine can interpret those events and perform the corresponding visual actions.

### 8. Functions

Functions allow reusable instructions to be defined and called.

```sema
function greet(player_name) {
    show(player_name)
}

greet("Welcome to Sema!")
```

Functions support parameters and return values.

```sema
function add_numbers(a, b) {
    return a + b
}

set result to add_numbers(10, 20)
show(result)
```

### 9. Arrays

Arrays store collections of values.

```sema
set scores to [10, 20, 30]

push(scores, 40)
remove(scores, 1)

show(scores)
show(length(scores))
```

Indexed access is also supported.

### 10. Comments

**Single-line comments**

```sema
// This is a comment
show("Hello!")
```

**Multiline comments**

```sema
/c
This is a
multiline comment.
/c
```

---

## How RCompiler Works

RCompiler processes Sema programs through a compilation and execution pipeline.

```text
          Sema Source Code
                  |
                  v
                Lexer
                  |
                  v
                Parser
                  |
                  v
          Semantic Analyzer
                  |
                  v
              Evaluator
                  |
                  v
       Structured GameAction Events
                  |
                  v
             Game Engine
```

### 1. Lexical Analysis

The lexer reads the source code and converts it into tokens.

It recognizes language elements such as identifiers, numbers, strings, operators, and keywords.

Invalid characters and malformed strings are reported as lexical errors.

### 2. Parsing

The parser organizes tokens into structured statements and expressions.

It checks whether the source code follows Sema's grammatical rules and reports syntax errors when the structure is invalid.

### 3. Semantic Analysis

The semantic analyzer checks whether a syntactically valid program follows Sema's language rules.

It detects problems such as:

- Undefined variables.
- Duplicate constants.
- Invalid constant modifications.
- Undefined functions.
- Duplicate function definitions.
- Incorrect function argument counts.
- Invalid built-in function usage.
- Return statements outside functions.

Semantic analysis can accumulate multiple errors instead of stopping at the first one.

### 4. Evaluation

The evaluator processes semantically valid programs and produces structured `GameAction` events.

These events represent operations such as:

- Variable creation and updates.
- Display output.
- Condition evaluation.
- Character movement.
- Loop execution.
- Function definitions and calls.
- Function returns.

### 5. Game Integration

An external game engine can consume these events and translate them into visual actions, animations, character movements, and interactions.

**RCompiler handles language processing and execution. The game engine handles the visual experience.**

This separation is a fundamental part of the project architecture.

---

## Diagnostics and Error Handling

RCompiler provides structured diagnostics to make compiler errors easier to understand and handle.

It distinguishes between four major error categories:

| Category | Description |
|---|---|
| Lexical | Invalid characters, strings, or comments |
| Syntax | Incorrectly structured instructions |
| Semantic | Violations of language rules |
| Runtime | Problems encountered during execution |

Compiler diagnostics can include:

- Stable diagnostic codes.
- Error categories.
- Severity levels.
- Descriptive error messages.
- Suggestions for correction where available.
- Source locations containing line and column information.
- Source-line excerpts where available.
- Caret indicators pointing to the reported error location.

Example diagnostic:

```text
SEM001 | SEMANTIC
 --> Line 3, Column 10
 error: Undefined variable 'score'
  |
3 | show(score)
  |      ^
 help: Declare the variable before using it.
```

The exact message, formatting, source excerpt, and suggestion depend on the diagnostic and available source information.

### Semantic Error Codes

RCompiler currently defines the following semantic error codes:

| Code | Description |
|---|---|
| SEM001 | Undefined variable |
| SEM002 | Duplicate constant |
| SEM003 | Constant name conflict |
| SEM004 | Constant modification |
| SEM005 | Undefined function |
| SEM006 | Duplicate function |
| SEM007 | Wrong function argument count |
| SEM008 | Return outside function |
| SEM009 | Invalid built-in usage |
| SEM010 | Constant declaration inside a function |

Semantic analysis can report multiple errors in one analysis pass.

Runtime errors use the code `RUN001`.

Runtime errors preserve source locations where available, including operations executed inside functions and loops.

---

## Execution Safety

RCompiler includes safeguards to prevent programs from consuming excessive resources.

Current protections include:

- A maximum execution-step limit.
- A maximum function-call depth.
- Division-by-zero detection.
- Array bounds validation.
- Validation of array operations.
- Runtime error reporting with source locations.

These safeguards help prevent infinite loops, excessive recursion, and invalid operations from proceeding unchecked.

---

## Public Rust API

RCompiler exposes a public Rust API for applications that need to compile, validate, and execute Sema programs.

The main entry points are:

- `compile`
- `compile_with_diagnostics`
- `run`

### Installation

Add RCompiler as a dependency in your Rust project's `Cargo.toml`:

```toml
[dependencies]
rcompiler = { path = "../rcompiler" }
```

Adjust the path to match your project structure.

### 1. `compile(source)`

Compiles and validates Sema source code without executing it.

It returns:

- `Ok(statements)` when compilation succeeds.
- `CompileError::Lexical` for lexical errors.
- `CompileError::Syntax` for syntax errors.
- `CompileError::Semantic` for semantic errors.

Example:

```rust
use rcompiler::compile;

fn main() {
    let source = r#"
        set score to 100
        show(score)
    "#;

    match compile(source) {
        Ok(statements) => {
            println!("Compilation successful!");
            println!("{:#?}", statements);
        }
        Err(error) => {
            eprintln!("{}", error);
        }
    }
}
```

### 2. `compile_with_diagnostics(source)`

Provides the compilation pipeline while preserving structured diagnostic information.

It returns:

- `CompileDiagnosticError::Lexical`
- `CompileDiagnosticError::Syntax`
- `CompileDiagnosticError::Semantic`

These errors provide access to structured diagnostic information, including error codes, categories, severity, messages, suggestions, and source locations.

Example:

```rust
use rcompiler::{compile_with_diagnostics, CompileDiagnosticError};

fn main() {
    let source = r#"
        show(missing_variable)
    "#;

    match compile_with_diagnostics(source) {
        Ok(statements) => {
            println!("Compilation successful!");
            println!("{:#?}", statements);
        }

        Err(CompileDiagnosticError::Lexical(error)) => {
            eprintln!("Lexical error: {}", error);
        }

        Err(CompileDiagnosticError::Syntax(error)) => {
            eprintln!("Syntax error: {}", error);
        }

        Err(CompileDiagnosticError::Semantic(errors)) => {
            for error in errors {
                eprintln!("{}", error.diagnostic());
            }
        }
    }
}
```

Use this function when an application needs to inspect or handle individual compiler errors programmatically.

### 3. `run(source)`

Compiles and executes a Sema program, returning structured execution events.

It accepts Sema source code directly, performs compilation internally, and then evaluates the resulting statements.

Example:

```rust
use rcompiler::run;

fn main() {
    let source = r#"
        set score to 100
        show(score)
        move(right, 3)
    "#;

    match run(source) {
        Ok(events) => {
            for event in events {
                println!("{:?}", event);
            }
        }

        Err(error) => {
            eprintln!("{}", error);
        }
    }
}
```

The returned events can be consumed by another application, including an educational game.

### API Design

The public API separates compilation from execution:

| Function | Purpose |
|---|---|
| `compile` | Compile and validate source code using the original error API |
| `compile_with_diagnostics` | Compile with structured diagnostic information |
| `run` | Compile and execute source code |

This gives application developers control over how they integrate Sema into their own systems.

---

## Project Structure

RCompiler is organized into separate Rust modules.

| File | Responsibility |
|---|---|
| `src/lib.rs` | Public compiler and execution API |
| `src/main.rs` | Executable entry point |
| `src/lexer.rs` | Tokenizes Sema source code |
| `src/parser.rs` | Parses tokens into statements and expressions |
| `src/semantic.rs` | Performs semantic validation |
| `src/evaluator.rs` | Evaluates programs and produces game actions |
| `src/diagnostics.rs` | Provides shared diagnostic structures and formatting |
| `tests/` | Contains automated regression and integration tests |
| `SEMA_SPEC.md` | Sema language specification |
| `LANGUAGE.md` | Language documentation |

---

## Running the Project

RCompiler is developed in Rust and uses Cargo.

Make sure Rust and Cargo are installed.

### Build the project

```powershell
cargo build
```

### Run the executable

```powershell
cargo run
```

### Run all tests

```powershell
cargo test
```

### Format the project

```powershell
cargo fmt --all
```

### Run Clippy

```powershell
cargo clippy --all-targets --all-features -- -D warnings
```

---

## Testing and Reliability

RCompiler includes automated tests covering the language-processing pipeline and execution behavior.

The test suite covers:

- Lexical analysis and invalid input.
- Parser syntax and malformed statements.
- Semantic validation and error reporting.
- Source-location preservation.
- Runtime errors.
- Function and loop execution safety.
- Compilation pipeline behavior.
- Structured compiler diagnostics.
- Public API compilation and execution.

The tests help protect existing language behavior as new features are introduced.

---

## Development Status

**RCompiler has an established Sema language foundation and an actively evolving implementation.**

The project currently includes:

- A Rust-based lexer.
- A structured parser.
- A semantic analyzer.
- An evaluator.
- Variables, constants, arrays, functions, and expressions.
- Conditional statements and loops.
- Movement instructions.
- Source-aware diagnostics.
- Structured execution events.
- Execution safety limits.
- A public Rust API.
- Automated regression and integration tests.

Diagnostic reporting includes structured error information, source excerpts, and caret indicators where source information is available.

Development continues toward a more complete language ecosystem and integration with interactive educational games.

---

## Long-Term Goals

The broader Sema project aims to:

1. Build an engaging visual programming-learning environment.
2. Connect programming instructions with visible character and object behavior.
3. Make programming errors easier to understand through interactive feedback.
4. Support different educational games and simulations.
5. Expand the language while maintaining consistency and reliability.
6. Make programming accessible to beginners while allowing learners to progress toward more advanced concepts.
7. Provide a reusable language engine for developers building educational experiences.

---

## Philosophy

Programming should not feel like memorizing rules without understanding them.

With Sema, the goal is to make every instruction meaningful, every result visible, and every mistake an opportunity to learn.

**Write code. See what happens. Learn by playing.**

---

*RCompiler is an actively developed open-source project. Language details and implementation status are documented in `SEMA_SPEC.md`.*

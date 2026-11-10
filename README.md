# Sema — A Language for Learning Through Play

**Sema** is a beginner-friendly programming language designed to make learning programming simple, intuitive, and enjoyable.

The idea behind Sema is simple: instead of learning programming through abstract instructions alone, learners should be able to write code, watch what happens, experiment, make mistakes, and understand how programming works through interaction.

Sema is being developed with the vision of powering interactive educational games where players learn programming by writing instructions, solving challenges, and exploring visual worlds.

---

## About RCompiler

**RCompiler** is the compiler and interpreter engine responsible for understanding and executing Sema programs.

It is built using **Rust** and provides the foundation for processing Sema source code and translating program instructions into structured execution events.

RCompiler is designed to remain independent of any particular graphics engine. This allows different games, simulations, and interactive learning environments to use the same language-processing engine.

## The Vision

Sema aims to make programming concepts visible and interactive.

Imagine a learner writing:

```sema
set(score, 100)

if (score > 50)
    show("Great job!")
else
    show("Keep trying!")
end

move(right, 3)
```

In a visual learning environment, these instructions could cause a character to move, display a message, or interact with objects in the game world.

The goal is to connect the code learners write with the actions they see.

Possible visual learning experiences include:

- **Variables:** Data represented by containers that characters can interact with.
- **Booleans:** Visual switches representing true and false.
- **Output:** Characters delivering messages to display points.
- **Movement:** Characters following instructions written in code.
- **Errors:** Visual obstacles that help learners understand and correct mistakes.
- **Functions:** Reusable instructions represented through meaningful in-game actions.

These are part of the broader vision for Sema's educational game ecosystem.

## Language Design

Sema is designed around readable, consistent syntax.

Its design goals include:

- Simple syntax that is approachable for beginners.
- Clear and predictable programming rules.
- Helpful error messages with source locations.
- Consistent command structures.
- Fundamental programming concepts without unnecessary complexity.
- Room to grow into more advanced programming experiences.

Sema uses commands with parentheses and comma-separated arguments.

For example:

```sema
set(name, "Sema")
show(name)
move(right, 3)
```

## Current Language Features

RCompiler currently supports the following Sema features:

### Variables and Constants

```sema
set(score, 100)
set(player_name, "Alex")

const(MAX_SCORE, 500)

show(score)
show(MAX_SCORE)
```

### Data Types

- Numbers
- Strings
- Booleans
- Arrays

### Arithmetic

```sema
set(total, 10 + 20)
set(difference, 30 - 10)
set(product, 5 * 4)
set(quotient, 20 / 2)
```

### Comparisons and Logic

```sema
if (score >= 50 and has_key)
    show("You can continue!")
end
```

Supported comparison operators:

- `==`
- `!=`
- `<`
- `>`
- `<=`
- `>=`

Supported logical operators:

- `and`
- `or`
- `not`

### Conditions

```sema
if (score > 50)
    show("You passed!")
else
    show("Try again!")
end
```

### Loops

Repeat loops:

```sema
repeat(4)
    move(right, 1)
end
```

While loops:

```sema
set(count, 0)

while (count < 5)
    set(count, count + 1)
end
```

### Movement

```sema
move(up, 2)
move(right, 4)
move(down, 1)
move(left, 3)
```

### Functions

```sema
define(greet, player_name)
    show(player_name)
end

greet("Welcome to Sema!")
```

Functions also support parameters and return values.

```sema
define(add_numbers, a, b)
    return(a + b)
end

set(result, add_numbers(10, 20))
show(result)
```

### Arrays

```sema
set(scores, [10, 20, 30])

push(scores, 40)

remove(scores, 1)

show(scores)
show(length(scores))
```

Nested arrays and indexed access are also supported.

### Comments

Single-line comments:

```sema
// This is a comment
show("Hello!")
```

Multiline comments:

```sema
/c
This is a
multiline comment.
c/
```

## How RCompiler Works

RCompiler processes Sema programs through a sequence of stages.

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

The lexer reads Sema source code and converts it into tokens.

### 2. Parsing

The parser organizes tokens into structured statements and expressions.

### 3. Semantic Analysis

The semantic analyzer checks whether the program follows Sema's language rules, identifying problems such as undefined variables, invalid function calls, and constant modifications.

### 4. Evaluation

The evaluator executes valid statements and produces structured execution events.

### 5. Game Integration

A game engine can consume these events and translate them into visual actions, animations, character movements, and interactions.

**RCompiler handles the programming logic. The game engine handles the visual experience.**

This separation is a fundamental part of the project's architecture.

## Public Rust API

RCompiler provides two main public functions for applications that want to work with Sema.

### `compile(source)`

Compiles and validates Sema source code without executing it.

```rust
use rcompiler::compile;

fn main() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    match compile(source) {
        Ok(program) => {
            println!("Compilation successful!");
            println!("{:#?}", program);
        }
        Err(error) => {
            eprintln!("{}", error);
        }
    }
}
```

### `run(source)`

Compiles and executes a Sema program, returning structured execution events.

```rust
use rcompiler::run;

fn main() {
    let source = r#"
        set(score, 100)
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

The returned events can be consumed by another application, including a future Sema educational game.

## Error Handling

RCompiler is designed to provide understandable diagnostics.

It distinguishes between four major categories of errors:

- **Lexical errors:** Problems with individual characters, strings, or comments.
- **Syntax errors:** Incorrectly structured Sema instructions.
- **Semantic errors:** Violations of language rules, such as undefined variables or invalid function usage.
- **Runtime errors:** Problems encountered while a program is executing.

Runtime diagnostics include source locations, making it easier to identify where a problem occurred.

Semantic analysis also supports multiple errors being reported together instead of stopping at the first issue.

## Execution Safety

RCompiler includes execution safeguards to prevent programs from consuming excessive resources.

These currently include:

- A maximum execution-step limit.
- A maximum function-call depth.

These protections help prevent infinite loops and excessive recursion from running indefinitely.

## Project Structure

The project is organized into separate modules:

| File | Responsibility |
|---|---|
| `src/lexer.rs` | Tokenizes Sema source code |
| `src/parser.rs` | Parses tokens into program statements |
| `src/semantic.rs` | Performs semantic validation |
| `src/evaluator.rs` | Executes programs and produces events |
| `src/lib.rs` | Exposes the public RCompiler API |
| `src/main.rs` | Provides the executable entry point |
| `tests/` | Contains regression and pipeline tests |
| `SEMA_SPEC.md` | Defines the Sema 1.0 language specification |

## Running the Project

RCompiler is developed in Rust and uses Cargo.

Run the project:

```powershell
cargo run
```

Run all tests:

```powershell
cargo test
```

## Testing and Reliability

The project includes automated tests covering:

- Lexer behavior and invalid input.
- Parser syntax and malformed statements.
- Semantic validation and error reporting.
- Runtime execution and error locations.
- Function and loop execution safety.
- Compilation pipeline behavior.
- Public API execution.

The test suite helps protect existing language behavior as new features are introduced.

## Development Status

**RCompiler has an established Sema 1.0 language foundation.**

The lexer, parser, semantic analyzer, evaluator, source-aware diagnostics, execution events, and public Rust API are implemented.

Development is continuing toward a more complete language ecosystem and integration with interactive educational games.

## Long-Term Goals

The broader Sema project aims to:

1. Build an engaging visual programming-learning environment.
2. Connect programming instructions with visible character and object behavior.
3. Make programming errors easier to understand through interactive feedback.
4. Support different types of educational games and simulations.
5. Expand the language carefully while maintaining consistency.
6. Make Sema accessible to beginners while allowing learners to progress toward more advanced concepts.

## Philosophy

Programming should not feel like memorizing rules without understanding them.

With Sema, the goal is to make every instruction meaningful, every result visible, and every mistake an opportunity to learn.

**Write code. See what happens. Learn by playing.**

---

*RCompiler is an actively developed open-source project. Language details and implementation status are documented in `SEMA_SPEC.md`.*

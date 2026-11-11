# Sema Programming Language
## Language Specification — Version 1.0

**Status:** Initial language specification  
**Implementation:** RCompiler (Rust)

---

## 1. Introduction

Sema is a beginner-friendly programming language designed for learning programming through interactive visual experiences.

Learners write simple instructions and observe how their programs behave in games, simulations, puzzles and other educational environments.

Sema prioritizes:

- Readable and consistent syntax.
- Simple programming concepts.
- Immediate visual feedback.
- Understandable error messages.
- Predictable program execution.
- Reusability across different educational games.

RCompiler is the Rust-based implementation responsible for processing Sema source code and producing structured execution events.

Sema is the programming language. RCompiler is its execution engine.

## 2. General Syntax Rules

Sema uses parentheses for commands and function calls. Multiple arguments are separated by commas.

Strings are enclosed in double quotation marks.

Code blocks are terminated using `end`.

Indentation is recommended for readability but does not define the boundaries of code blocks.

Statements execute in source order unless a control-flow statement changes execution.

Example:

```sema
set(score, 100)
show(score)
```

## 3. Comments

Sema supports single-line and multiline comments.

### 3.1 Single-line comments

Use `//` to begin a single-line comment.

```sema
// This is a comment
set(score, 100)
```

### 3.2 Multiline comments

Use `/c` to begin a multiline comment and `c/` to end it.

```sema
/c
This is a multiline comment.
It can span several lines.
c/
```

Comments are ignored during program execution.

Multiline comments cannot be nested. An unterminated multiline comment produces a lexer error.

## 4. Data Types

Sema supports the following value types:

| Type | Example |
|---|---|
| Number | `100` |
| String | `"Hello"` |
| Boolean | `true` |
| Boolean | `false` |
| Array | `[10, 20, 30]` |

Arrays can contain nested arrays and supported Sema values.

Example:

```sema
set(player, "Alex")
set(score, 100)
set(has_key, true)
set(inventory, ["key", "map", "coin"])
```

## 5. Variables

Variables are created and updated using `set()`.

```sema
set(score, 100)
set(player_name, "Alex")
set(has_key, true)
```

Existing variables can be updated:

```sema
set(score, score + 10)
```

Variables are dynamically typed. Their values can use the supported Sema data types.

## 6. Constants

Constants are declared using `const()`.

```sema
const(MAX_SCORE, 100)
const(PLAYER_SPEED, 5)
```

Constants cannot be modified after declaration.

Constant names cannot conflict with existing variable or function names.

Constant declarations are not permitted inside function bodies.

Example:

```sema
const(MAX_SCORE, 100)

set(score, 50)
show(MAX_SCORE)
```

## 7. Output

Use `show()` to produce an output event.

```sema
show("Welcome to Sema!")
show(score)
show(score + 20)
```

The evaluator produces structured output events rather than directly controlling a graphical display.

A game engine can consume these events and decide how output should appear to the learner.

## 8. Arithmetic Operators

Sema supports four arithmetic operators.

| Operator | Operation |
|---|---|
| `+` | Addition |
| `-` | Subtraction |
| `*` | Multiplication |
| `/` | Division |

Example:

```sema
set(total, 10 + 20)
set(difference, 50 - 10)
set(product, 5 * 4)
set(quotient, 20 / 2)
```

Division by zero produces a runtime error.

## 9. Comparison Operators

Sema supports the following comparison operators:

| Operator | Meaning |
|---|---|
| `==` | Equal |
| `!=` | Not equal |
| `<` | Less than |
| `>` | Greater than |
| `<=` | Less than or equal |
| `>=` | Greater than or equal |

Example:

```sema
if (score >= 50)
    show("Level completed!")
end
```

Equality and inequality comparisons also support Boolean values.

## 10. Logical Operators

Sema supports three logical operators:

- `and`
- `or`
- `not`

Example:

```sema
set(has_key, true)
set(door_open, false)

if (has_key and not door_open)
    show("You can open the door!")
end
```

Logical evaluation supports short-circuit behavior.

This means the second operand is not evaluated when the first operand already determines the result.

## 11. Conditional Statements

Conditional statements allow a program to choose which instructions to execute.

### 11.1 If

```sema
if (score > 50)
    show("Excellent!")
end
```

### 11.2 If and else

```sema
if (has_key)
    show("Door unlocked!")
else
    show("Find the key!")
end
```

The `end` keyword terminates the conditional block.

## 12. Repeat Loops

Use `repeat()` to execute a block a specified number of times.

```sema
repeat(4)
    move(right, 1)
end
```

The evaluator produces loop-related execution events that allow a game engine to represent the loop's progress.

## 13. While Loops

Use `while()` to execute instructions repeatedly while a condition remains true.

```sema
set(count, 0)

while (count < 5)
    set(count, count + 1)
end
```

The loop ends when its condition becomes false or execution is interrupted by a runtime failure.

## 14. Movement Commands

Sema supports four movement directions:

- `up`
- `down`
- `left`
- `right`

Use `move()` to produce a movement event.

```sema
move(right, 3)
move(up, 2)
move(left, 1)
```

Movement commands describe intended movement. They do not directly control graphics, coordinates or a particular game engine.

The receiving game engine determines how movement events are represented visually.

## 15. Functions

Functions allow reusable instructions to be defined and called.

Use `define()` to declare a function.

```sema
define(greet)
    show("Welcome!")
end

greet()
```

### 15.1 Parameters

Functions can receive parameters.

```sema
define(move_player, direction, distance)
    move(direction, distance)
end

move_player(right, 4)
```

### 15.2 Return values

Use `return()` to return an expression from a function.

```sema
define(add, a, b)
    return(a + b)
end

set(result, add(10, 20))
show(result)
```

Functions support:

- Function definitions.
- Function calls.
- Parameters.
- Return values.
- Function execution events.

Calling a function with an incorrect number of arguments produces a semantic error.

## 16. Arrays

Arrays store multiple values in an ordered collection.

### 16.1 Creating arrays

```sema
set(scores, [10, 20, 30])
```

### 16.2 Reading elements

Array indexes begin at zero.

```sema
show(scores[0])
```

### 16.3 Updating elements

```sema
set(scores[1], 50)
```

### 16.4 Nested arrays

Arrays can contain other arrays.

```sema
set(levels, [[1, 2], [3, 4]])

show(levels[0][1])
```

### 16.5 Adding elements

Use `push()` to add an element to an array.

```sema
push(scores, 40)
```

### 16.6 Removing elements

Use `remove()` to remove an element by index.

```sema
remove(scores, 1)
```

### 16.7 Getting array length

Use `length()` to obtain the number of elements in an array.

```sema
show(length(scores))
```

Invalid array indexes produce runtime errors.

## 17. Built-in Operations

Sema provides built-in commands and functions.

### 17.1 Commands

| Command | Purpose |
|---|---|
| `set(name, value)` | Create or update a variable |
| `const(name, value)` | Declare a constant |
| `show(value)` | Produce an output event |
| `move(direction, distance)` | Produce a movement event |
| `push(array, value)` | Add an array element |
| `remove(array, index)` | Remove an array element |

### 17.2 Built-in function

| Function | Purpose |
|---|---|
| `length(array)` | Return the number of array elements |

These operations are handled by RCompiler and are not ordinary user-defined functions.

## 18. Structured Execution Events

RCompiler produces structured events representing program execution.

Event categories include:

- Variable creation and updates.
- Constant declarations.
- Output.
- Condition evaluation.
- Player movement.
- Loop start and iteration.
- Loop completion.
- Function definition.
- Function calls.
- Function returns.
- Function completion.

Execution events carry source-location information where applicable.

A game engine can consume these events to:

- Animate characters.
- Visualize variables as containers.
- Represent Boolean values as switches.
- Display program output.
- Show function calls and returns.
- Illustrate loops and conditional execution.
- Explain program behavior to learners.

The execution-event interface separates language execution from graphical presentation.

## 19. Error Handling and Diagnostics

Sema programs can encounter errors during lexical analysis, parsing, semantic analysis and runtime execution.

RCompiler distinguishes between four major error categories:

| Category | Description |
|---|---|
| Lexical | Invalid characters, strings or comments |
| Syntax | Incorrectly structured instructions |
| Semantic | Violations of language rules |
| Runtime | Problems encountered during execution |

### 19.1 Structured Diagnostics

RCompiler provides structured compiler diagnostics through its public Rust API.

Compiler diagnostics can contain:

- A stable diagnostic code.
- An error category.
- A severity level.
- An explanatory message.
- A suggested correction where available.
- A source location containing line and column information.
- The relevant source-line excerpt where available.

When a source excerpt is available, the diagnostic formatter can display the relevant line and a caret (`^`) indicating the reported column.

Example diagnostic presentation:

```text
SEM001 | SEMANTIC
 --> Line 3, Column 10
 error: Undefined variable 'score'
  |
3 | show(score)
  |      ^
 help: Declare the variable before using it.
```

The exact formatting, source excerpt and suggestion depend on the diagnostic and available source information.

### 19.2 Lexer Errors

Lexer errors occur when source code contains invalid lexical structures, such as invalid characters, unterminated strings or unterminated multiline comments.

### 19.3 Parser Errors

Parser errors occur when source code does not follow the language grammar.

Examples include incomplete statements, unexpected tokens and invalid syntax.

### 19.4 Semantic Errors

Semantic errors occur when a program violates language rules.

RCompiler uses the following semantic error codes:

| Code | Error |
|---|---|
| SEM001 | Undefined variable |
| SEM002 | Duplicate constant |
| SEM003 | Constant name conflict |
| SEM004 | Constant modification |
| SEM005 | Undefined function |
| SEM006 | Duplicate function |
| SEM007 | Wrong function argument count |
| SEM008 | Return outside a function |
| SEM009 | Invalid built-in usage |
| SEM010 | Constant declaration inside a function |

Semantic analysis can accumulate multiple errors in one analysis pass instead of stopping at the first semantic error.

### 19.5 Runtime Errors

Runtime errors use the code `RUN001`.

Examples include:

- Division by zero.
- Array index out of bounds.
- Invalid array removal.

Runtime diagnostics include the error code, source location where available, and a description of the problem.

Runtime errors can preserve the original source location of an operation, including operations executed inside functions and loops.

## 20. Execution Architecture

Sema uses a staged execution architecture:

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
       Semantic Analysis
               |
               v
           Evaluator
               |
               v
    Structured Execution Events
               |
               v
          Game Engine
               |
               v
     Visual Learning Experience
```

Each stage has a distinct responsibility:

- **Lexer:** Converts source text into tokens.
- **Parser:** Converts tokens into program structures.
- **Semantic analyzer:** Checks program rules and reports semantic errors.
- **Evaluator:** Executes valid program structures and produces events.
- **Game engine:** Consumes events and represents execution visually.

RCompiler is independent of the graphical engine.

Different educational games and simulations can consume the same execution-event interface and represent program behavior in different ways.

## 21. Version 1.0 Stability Policy

Sema 1.0 establishes the initial documented language contract.

Future development should follow these principles:

1. Preserve existing valid programs wherever possible.
2. Include regression tests for new and modified behavior.
3. Maintain predictable execution events.
4. Preserve useful source-location information.
5. Introduce new syntax deliberately.
6. Document new language features before treating them as stable.
7. Avoid silently changing the meaning of existing commands.

Features not documented as implemented in this specification must not be assumed to be supported.

Unspecified behavior should be treated as implementation-dependent until formally documented and tested.

---

**Sema 1.0**

*Learn by writing code. Experience by watching it run.*

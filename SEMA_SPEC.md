
# Sema Programming Language
## Official Language Specification — Version 1.0

---

## 1. Introduction

Sema is a beginner-friendly programming language designed for learning programming through interactive visual experiences.

Sema allows learners to write simple instructions and observe how their programs behave in a game or simulation.

Sema prioritizes:
- Readable syntax.
- Simple and consistent commands.
- Immediate visual feedback.
- Clear error messages.
- Predictable program execution.
- Reusability across different educational games.

RCompiler is the Rust-based engine responsible for processing Sema programs.

## 2. General Syntax Rules

- Commands use parentheses.
- Multiple arguments are separated by commas.
- Strings use double quotation marks.
- Code blocks are closed using `end`.
- Keywords are case-sensitive.
- Statements execute from top to bottom unless control flow changes execution.
- Whitespace and indentation improve readability.

Example:

```sema
set(score, 100)
show(score)
```

## 3. Comments

### Single-line comments

```sema
// This is a comment
set(score, 100)
```

### Multiline comments

```sema
/c
This is a multiline comment.
It can span several lines.
c/
```

Comments are ignored during execution.

Multiline comments cannot be nested.

## 4. Data Types

Sema supports:

| Type | Example |
|---|---|
| Number | `100` |
| String | `"Hello"` |
| Boolean | `true` |
| Boolean | `false` |
| Array | `[10, 20, 30]` |

Arrays can contain nested arrays and supported value types.

## 5. Variables

Create or update variables using `set()`.

```sema
set(score, 100)
set(player_name, "Alex")
set(has_key, true)
```

Variables can be updated:

```sema
set(score, score + 10)
```

Variables are dynamically typed.

## 6. Constants

Declare constants using `const()`.

```sema
const(MAX_SCORE, 100)
const(PLAYER_SPEED, 5)
```

Constants cannot be reassigned.

Constant names cannot conflict with existing variables or functions.

Constants must be declared outside functions.

## 7. Output

Use `show()` to produce output events.

```sema
show("Welcome to Sema!")
show(score)
show(score + 20)
```

Output is represented by structured execution events so a game engine can display it visually.

## 8. Arithmetic

Supported operators:

| Operator | Operation |
|---|---|
| `+` | Addition |
| `-` | Subtraction |
| `*` | Multiplication |
| `/` | Division |

Examples:

```sema
set(total, 10 + 20)
set(difference, 50 - 10)
set(product, 5 * 4)
set(quotient, 20 / 2)
```

Division by zero produces a runtime error.

## 9. Comparisons

Supported operators:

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

Sema supports:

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

## 11. Conditional Statements

### If

```sema
if (score > 50)
    show("Excellent!")
end
```

### If and else

```sema
if (has_key)
    show("Door unlocked!")
else
    show("Find the key!")
end
```

## 12. Repeat Loops

Use `repeat()` to execute instructions a fixed number of times.

```sema
repeat(4)
    move(right, 1)
end
```

## 13. While Loops

Use `while()` to execute instructions while a condition remains true.

```sema
set(count, 0)

while (count < 5)
    set(count, count + 1)
end
```

## 14. Movement

Sema supports directional movement:

- `up`
- `down`
- `left`
- `right`

Example:

```sema
move(right, 3)
move(up, 2)
move(left, 1)
```

Movement produces structured events rather than directly controlling graphics.

## 15. Functions

Define reusable instructions using `define()`.

```sema
define(greet)
    show("Welcome!")
end

greet()
```

### Parameters

```sema
define(move_player, direction, distance)
    move(direction, distance)
end

move_player(right, 4)
```

### Return values

```sema
define(add, a, b)
    return(a + b)
end

set(result, add(10, 20))
show(result)
```

Functions support parameters, return values and function calls.

## 16. Arrays

Create arrays:

```sema
set(scores, [10, 20, 30])
```

Read elements:

```sema
show(scores[0])
```

Update elements:

```sema
set(scores[1], 50)
```

Nested arrays:

```sema
set(levels, [[1, 2], [3, 4]])
show(levels[0][1])
```

### Array operations

Add an element:

```sema
push(scores, 40)
```

Remove an element by index:

```sema
remove(scores, 1)
```

Get the number of elements:

```sema
show(length(scores))
```

Array indexing starts at zero.

Invalid array indexes produce runtime errors.

## 17. Built-in Functions

| Function | Purpose |
|---|---|
| `show(value)` | Produce output |
| `move(direction, distance)` | Produce movement |
| `push(array, value)` | Add an array element |
| `remove(array, index)` | Remove an array element |
| `length(array)` | Return array length |

## 18. Runtime Execution Events

RCompiler produces structured events representing program behavior.

Supported event categories include:

- Variable creation.
- Variable updates.
- Output.
- Condition evaluation.
- Player movement.
- Loop start.
- Loop iteration.
- Loop completion.
- Function definition.
- Function call.
- Function return.
- Function completion.

Execution events carry source-location information.

The game engine can consume these events to animate characters, visualize variables, display output and explain program behavior.

## 19. Error Handling

Sema distinguishes between:

### Lexer errors

Invalid characters, malformed strings and invalid comment structures.

### Parser errors

Invalid syntax and incomplete statements.

### Semantic errors

Examples include:
- Undefined variables.
- Duplicate constants.
- Constant modification.
- Undefined functions.
- Duplicate functions.
- Incorrect function argument counts.
- Invalid built-in usage.
- Return outside functions.
- Invalid constant declarations.

Semantic diagnostics use error codes SEM001–SEM010.

### Runtime errors

Runtime failures use the RUN001 error code.

Examples include:
- Division by zero.
- Array index out of bounds.
- Invalid array removal.

Runtime errors include source locations and problem descriptions.

## 20. Execution Architecture

Sema follows this execution pipeline:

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

RCompiler is independent of the graphics engine.

Different educational games can consume the same execution-event interface and represent program behavior in different ways.

## 21. Version 1.0 Stability Policy

Sema 1.0 establishes the initial stable language contract.

Future changes should:
- Preserve existing valid programs.
- Include regression tests.
- Maintain predictable execution events.
- Preserve useful source locations.
- Introduce new syntax only through deliberate versioned changes.

Features not documented as implemented in this specification must not be assumed to be supported.

---

**Sema 1.0 — Learn by writing code. Experience by watching it run.**

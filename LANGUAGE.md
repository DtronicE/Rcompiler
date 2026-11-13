# Sema Language Guide

**Language:** Sema
**Compiler and interpreter:** RCompiler
**Package version:** 0.1.0
**Status:** Active development

---

## 1. Introduction

Sema is a beginner-friendly programming language designed to make learning programming intuitive, readable, and enjoyable.

Its syntax uses readable commands while retaining fundamental programming concepts such as variables, constants, expressions, conditions, loops, functions, and arrays.

Sema programs are written in `.sm` source files and processed by RCompiler, a compiler and interpreter implemented in Rust.

## 2. Design Principles

Sema is designed around the following principles:

- Readable and beginner-friendly syntax.
- Simple and consistent language rules.
- Minimal unnecessary punctuation.
- Clear and helpful error messages.
- Predictable program execution.
- Support for learning fundamental programming concepts.
- Structured execution events that can be used by external applications.

## 3. Basic Program Structure

Sema programs consist of instructions written one after another.

Commands use parentheses, and arguments are separated by commas.

Example:

```sema
show("Welcome to Sema!")

set(score, 100)

show(score)
```

Output:

```text
Welcome to Sema!
100
```

Sema does not use indentation to determine code blocks. Blocks are terminated using the `end` keyword.

## 4. Comments

Comments allow programmers to write explanations that are ignored during execution.

### Single-line comments

Use `//`:

```sema
// This is a single-line comment

show("Hello!")
```

### Multiline comments

Use `/c` to begin a multiline comment and `c/` to close it:

```sema
/c
This is a multiline comment.
It can contain several lines.
c/

show("Program started")
```

Multiline comments cannot be nested.

## 5. Displaying Output

The `show()` command displays a value.

It supports strings, numbers, Boolean values, variables, and expressions.

Examples:

```sema
show("Hello, world!")

show(100)

show(true)

set(score, 50)
show(score)

show(10 + 20)
```

## 6. Variables

Variables store values that can be used and updated throughout a program.

Use `set()` to create or update a variable.

Syntax:

```sema
set(name, value)
```

Example:

```sema
set(score, 100)
set(player_name, "Alex")

show(score)
show(player_name)
```

Updating a variable:

```sema
set(score, 100)
set(score, 150)

show(score)
```

Output:

```text
150
```

Variables must be declared before they are used.

Variable names may contain letters, numbers, and underscores. They must begin with a letter or underscore.

## 7. Constants

Constants store values that cannot be changed after declaration.

Use `const()` to declare a constant.

Syntax:

```sema
const(NAME, value)
```

Constant names must begin with an uppercase letter and may contain uppercase letters, numbers, and underscores.

Example:

```sema
const(MAX_SCORE, 100)
const(GAME_NAME, "Sema Adventure")

show(MAX_SCORE)
show(GAME_NAME)
```

Constants cannot:

- Be declared more than once.
- Have the same name as an existing variable.
- Be modified after declaration.
- Be declared inside a function.
- Be modified through array operations.

Attempting to modify a constant produces an error.

## 8. Data Types

Sema currently supports four fundamental value types.

| Type | Description | Example |
|---|---|---|
| Number | Whole numbers | `100`, `-5` |
| String | Text values | `"Hello"` |
| Boolean | True or false | `true`, `false` |
| Array | Collections of values | `[1, 2, 3]` |

Numbers use signed 64-bit integer representation.

Strings are written using double quotation marks.

Boolean values use lowercase `true` and `false`.

## 9. Arithmetic

Sema supports four arithmetic operators.

| Operator | Operation | Example |
|---|---|---|
| `+` | Addition | `10 + 5` |
| `-` | Subtraction | `10 - 5` |
| `*` | Multiplication | `10 * 5` |
| `/` | Division | `10 / 5` |

Example:

```sema
set(a, 10)
set(b, 5)

show(a + b)
show(a - b)
show(a * b)
show(a / b)
```

Arithmetic operations require numeric values.

Division by zero and integer overflow produce runtime errors.

## 10. Comparisons

Comparison operators compare two values and produce a Boolean result.

| Operator | Meaning |
|---|---|
| `==` | Equal to |
| `!=` | Not equal to |
| `<` | Less than |
| `>` | Greater than |
| `<=` | Less than or equal to |
| `>=` | Greater than or equal to |

Example:

```sema
set(score, 85)

show(score > 50)
show(score == 85)
show(score != 100)
```

Numbers support all comparison operators.

Strings and Boolean values support equality and inequality comparisons.

Comparing incompatible value types produces a runtime error.

## 11. Logical Operators

Logical operators combine or reverse Boolean expressions.

| Operator | Meaning |
|---|---|
| `and` | True when both expressions are true |
| `or` | True when at least one expression is true |
| `not` | Reverses a Boolean value |

Example:

```sema
set(age, 20)
set(has_permission, true)

show(age >= 18 and has_permission)

show(age < 18 or has_permission)

show(not false)
```

Logical operators require Boolean values.

The `and` and `or` operators use short-circuit evaluation.

## 12. Conditional Statements

Conditional statements allow a program to make decisions.

Use `if`, optionally followed by `else`, and finish the block with `end`.

Syntax:

```sema
if (condition)
    statements
else
    statements
end
```

Example:

```sema
set(score, 75)

if (score >= 50)
    show("You passed!")
else
    show("Try again!")
end
```

Conditions must evaluate to Boolean values.

The `else` block is optional.

## 13. Repetition with repeat

The `repeat()` command executes a block a specified number of times.

Syntax:

```sema
repeat(count)
    statements
end
```

Example:

```sema
repeat(5)
    show("Hello!")
end
```

The count must be a non-negative number.

A variable can also be used:

```sema
set(times, 3)

repeat(times)
    show("Repeating")
end
```

## 14. Repetition with while

The `while` command repeatedly executes a block while its condition remains true.

Syntax:

```sema
while (condition)
    statements
end
```

Example:

```sema
set(counter, 1)

while (counter <= 5)
    show(counter)
    set(counter, counter + 1)
end
```

The condition must evaluate to a Boolean value.

A `while` loop can continue indefinitely if its condition never becomes false. RCompiler has an execution-step limit to prevent unbounded execution.

## 15. Arrays

Arrays store multiple values in one variable.

Arrays use square brackets, with elements separated by commas.

Example:

```sema
set(numbers, [10, 20, 30])

show(numbers)
```

Arrays can contain different supported value types.

```sema
set(items, ["apple", 10, true])

show(items)
```

### Accessing array elements

Array indexing starts at zero.

```sema
set(numbers, [10, 20, 30])

show(numbers[0])
show(numbers[1])
show(numbers[2])
```

### Updating array elements

Use `set()` with an indexed variable:

```sema
set(numbers, [10, 20, 30])

set(numbers[1], 99)

show(numbers)
```

### Adding elements with push

Use `push()` to append an element to an existing mutable array.

```sema
set(inventory, ["sword", "shield"])

push(inventory, "potion")

show(inventory)
```

### Removing elements with remove

Use `remove()` to remove an element at a specified index.

```sema
set(inventory, ["sword", "shield", "potion"])

remove(inventory, 1)

show(inventory)
```

### Getting array length

Use `length()` to get the number of elements in an array.

```sema
set(numbers, [10, 20, 30])

show(length(numbers))
```

Array indices must be non-negative integers within the array's bounds.

The `push()` and `remove()` operations require a mutable array variable and cannot modify constant arrays.

## 16. Functions

Functions allow programmers to organize reusable instructions.

Use `define()` to declare a function.

Syntax:

```sema
define(function_name, parameter1, parameter2)
    statements
end
```

Example:

```sema
define(greet, name)
    show(name)
end

greet("Alex")
greet("Sam")
```

Functions can accept parameters.

### Returning values

Use `return()` to return a value from a function.

Example:

```sema
define(add, a, b)
    return(a + b)
end

show(add(10, 20))
```

Output:

```text
30
```

A function call used as an expression must return a value.

### Function rules

- Function names must be unique.
- Functions must be defined before they are called.
- The number of arguments must match the number of parameters.
- Parameters cannot shadow existing constants.
- `return()` can only be used inside a function.
- Constants cannot be declared inside functions.

Function execution uses a local variable scope initialized from the caller's current variables. Changes to local variables do not update the caller's variables.

RCompiler also enforces a maximum function call depth.

## 17. Modules

Modules allow Sema programs to organize code across multiple source files.

Use `import` to import a module.

Example:

```sema
import math_tools

show(math_tools.double(10))
```

Module functions are called using the module name, a dot, and the function name.

```sema
module_name.function_name(arguments)
```

Module rules:

- A module must be imported before its functions are used.
- A module cannot be imported more than once.
- Imports must be declared outside functions.
- Module loading and resolution are handled by RCompiler.

Module imports allow programs to reuse code without placing everything in a single source file.

## 18. Movement

The `move()` command represents directional character movement.

Syntax:

```sema
move(direction, distance)
```

Supported directions:

- `up`
- `down`
- `left`
- `right`

Example:

```sema
move(up, 2)
move(right, 4)
move(down, 1)
move(left, 3)
```

The direction must be one of the supported direction values, and the distance must be a non-negative number.

Movement produces a structured execution event. A graphical application or game engine can use this event to perform the actual visual movement.

## 19. Execution Events

RCompiler produces structured events while evaluating a Sema program.

These events describe what happens during execution.

Examples include:

- Variable creation and updates.
- Display output.
- Condition evaluation.
- Character movement.
- Loop execution.
- Function definition and calls.
- Function returns and completion.

Execution events provide a foundation for external applications to visualize program behavior.

They do not, by themselves, provide a complete graphical interface or game engine.

## 20. Runtime Safety

RCompiler includes safeguards to prevent certain forms of unbounded execution.

Current limits include:

| Limit | Value |
|---|---:|
| Maximum execution steps | 100,000 |
| Maximum function call depth | 100 |

Runtime errors can occur for situations such as:

- Division by zero.
- Arithmetic overflow.
- Invalid arithmetic operand types.
- Invalid comparison types.
- Non-Boolean conditions.
- Invalid movement directions.
- Negative loop counts.
- Invalid array indices.
- Accessing elements outside array bounds.
- Invalid array operations.
- Calling a function that does not return a value when a value is required.

## 21. Error Reporting

RCompiler provides structured diagnostics to help programmers understand and fix errors.

Diagnostics can include:

- Error code.
- Category.
- Severity.
- Description.
- Suggested correction.
- Source file.
- Line and column.
- Source code excerpt.
- Source range for lexical, syntax, and semantic diagnostics.

Diagnostic categories include lexical, syntax, semantic, module, and runtime errors.

Examples of diagnostic codes include:

| Prefix | Category |
|---|---|
| `LEX` | Lexical errors |
| `PAR` | Syntax errors |
| `SEM` | Semantic errors |
| `RUN` | Runtime errors |
| `MOD` | Module loading errors |

The separate `sema-diagnostics` command can also produce structured JSON diagnostic output.

## 22. Complete Example Program

The following program combines variables, constants, functions, arrays, conditions, and loops.

```sema
const(PASS_MARK, 50)

define(calculate_total, first, second)
    return(first + second)
end

set(player_name, "Alex")

set(scores, [70, 85, 90])

set(total, calculate_total(scores[0], scores[1]))

show("Player:")
show(player_name)

show("Total:")
show(total)

if (total >= PASS_MARK)
    show("Congratulations! You passed.")
else
    show("Keep practicing!")
end

repeat(3)
    show("Keep learning Sema!")
end
```

## 23. Running Sema Programs

RCompiler provides a command-line interface named `sema`.

Run a source program:

```powershell
sema run program.sm
```

Check a source program without executing it:

```powershell
sema check program.sm
```

Build a compiled artifact:

```powershell
sema build program.sm
```

Run a compiled artifact:

```powershell
sema run program.sema
```

The `.sm` extension is used for Sema source files. The `.sema` extension is used for compiled program artifacts.

## 24. Development Status

Sema is actively evolving alongside RCompiler.

The current implementation includes:

- Lexical analysis.
- Syntax parsing.
- Semantic analysis.
- Variables and constants.
- Arithmetic and logical expressions.
- Conditional statements.
- Repetition and while loops.
- Arrays and array operations.
- Functions and return values.
- Module loading.
- Structured diagnostics.
- Source ranges for lexical, syntax, and semantic errors.
- Program evaluation and execution events.
- Compiled program artifacts.
- Command-line tools.

### Future development

Potential areas for future development include:

- Interactive visual programming experiences.
- A graphical execution environment.
- Game-engine integration.
- More educational tools and debugging features.
- Additional language features and standard libraries.

These are development goals, not claims that all such features are already implemented.

## 25. Development Philosophy

Sema aims to make programming easier to learn without hiding the fundamental ideas behind programming.

Its development prioritizes readability, predictable behavior, helpful diagnostics, and a gradual introduction of programming concepts.

The language and its implementation will continue to evolve as RCompiler develops.

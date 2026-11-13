# Sema Programming Language

## Language Specification — RCompiler 0.1.0

**Language:** Sema
**Implementation:** RCompiler (Rust)
**Specification status:** Implementation-aligned specification
**Development status:** Active development

---

## 1. Introduction

Sema is a beginner-friendly programming language designed to make programming intuitive, readable, and accessible.

RCompiler is the Rust-based compiler and interpreter responsible for processing, validating, and executing Sema programs.

Sema provides readable syntax for:

- Variables and constants
- Arithmetic and logical expressions
- Conditional statements and loops
- Functions and return values
- Arrays and built-in array operations
- Module imports
- Movement instructions

The language is designed to support interactive programming experiences. Its structured execution events allow external applications to observe program behavior and provide visual feedback.

This specification documents the language features currently implemented in RCompiler. It describes the present implementation and does not guarantee permanent language or artifact-format stability.

## 2. Source Files and Program Structure

### 2.1 Source File Extension

Sema source files use the `.sm` extension.

Example:

```text
program.sm
```

### 2.2 Statements

A Sema program consists of statements.

Statements generally use function-style syntax with parentheses and comma-separated arguments.

```sema
set(score, 100)
show(score)
```

Control-flow and function blocks are terminated using the `end` keyword.

```sema
if (score >= 50)
    show("Passed")
end
```

### 2.3 Whitespace and Indentation

Whitespace separates tokens and improves readability.

Indentation is not significant to the parser and does not determine block structure.

The `end` keyword determines where supported blocks terminate.

## 3. Lexical Structure

### 3.1 Identifiers

Identifiers begin with a Unicode alphabetic character or underscore.

Subsequent characters may include Unicode alphanumeric characters and underscores.

Examples:

```sema
score
player_name
_value
level2
```

Identifiers are case-sensitive.

### 3.2 Keywords

The following words are reserved:

```text
set
const
show
move
if
else
end
repeat
while
define
return
import
true
false
and
or
not
```

Reserved words cannot be used as ordinary identifiers.

### 3.3 Numbers

Numbers are signed 64-bit integers.

Integer literals consist of ASCII decimal digits.

Negative values are represented using the unary minus operator.

Examples:

```sema
set(a, 10)
set(b, -25)
```

Decimal and floating-point literals are not currently supported.

### 3.4 Strings

Strings are enclosed in double quotation marks.

```sema
show("Hello, Sema!")
```

The current lexer does not implement string escape sequences.

### 3.5 Comments

Single-line comments begin with `//` and continue to the end of the line.

```sema
// This is a comment
show("Hello")
```

Multiline comments begin with `/c` and terminate with `c/`.

```sema
/c
This is a multiline comment.
c/
```

Multiline comments are not nested.

An unterminated multiline comment produces a lexical diagnostic.

### 3.6 Operators and Punctuation

The lexer recognizes the following operators and punctuation.

**Arithmetic operators**

```text
+ - * /
```

**Comparison operators**

```text
== != < > <= >=
```

**Other operators**

```text
=
```

**Punctuation**

```text
( ) [ ] , .
```

A standalone `!` is invalid. It is recognized only as part of `!=`.

## 4. Data Types

Sema currently supports four value types.

| Type | Description | Example |
|---|---|---|
| Number | Signed 64-bit integer | `42` |
| String | Text value | `"Hello"` |
| Boolean | Logical value | `true` |
| Array | Ordered collection | `[1, 2, 3]` |

Arrays may contain mixed types and nested arrays.

```sema
set(values, [10, "Hello", true])
set(matrix, [[1, 2], [3, 4]])
```

## 5. Variables and Constants

### 5.1 Variable Declaration

Variables are declared and updated using `set()`.

```sema
set(score, 100)
set(name, "Alex")
```

A variable must be declared before it is referenced.

### 5.2 Constant Declaration

Constants are declared using `const()`.

```sema
const(MAX_SCORE, 100)
```

Constant names must begin with an uppercase letter and contain only uppercase letters, digits, and underscores.

Constants:

- Cannot be redeclared.
- Cannot conflict with existing variable names.
- Cannot be modified.
- Cannot be declared inside function bodies.
- Cannot be modified through indexed assignment or mutable array operations.

### 5.3 Assignment

Variable assignment uses `set()`.

```sema
set(score, 50)
set(score, 75)
```

Array element assignment uses the indexed form:

```sema
set(values, [10, 20, 30])
set(values[1], 99)
```

Indexed assignment requires an existing mutable array variable.

## 6. Expressions and Operators

### 6.1 Arithmetic

The supported arithmetic operators are:

| Operator | Operation |
|---|---|
| `+` | Addition |
| `-` | Subtraction |
| `*` | Multiplication |
| `/` | Division |

Arithmetic operators require numeric operands.

Division by zero produces a runtime error.

Arithmetic overflow is detected and reported as a runtime error.

### 6.2 Comparison

The supported comparison operators are:

| Operator | Meaning |
|---|---|
| `==` | Equal |
| `!=` | Not equal |
| `<` | Less than |
| `>` | Greater than |
| `<=` | Less than or equal |
| `>=` | Greater than or equal |

Numbers support all comparison operators.

Strings and booleans support equality and inequality comparisons.

Incompatible operand types produce runtime errors.

### 6.3 Logical Operators

Sema supports:

| Operator | Meaning |
|---|---|
| `and` | Logical AND |
| `or` | Logical OR |
| `not` | Logical NOT |

Logical operators require boolean operands.

The `and` and `or` operators use short-circuit evaluation.

### 6.4 Operator Precedence

Expressions are parsed according to the following precedence, from lowest to highest:

1. Logical OR
2. Logical AND
3. Comparisons
4. Addition and subtraction
5. Multiplication and division
6. Unary logical NOT
7. Primary expressions

Parentheses can be used to explicitly group expressions.

## 7. Conditional Statements

### 7.1 If Statement

The `if` statement executes a block when its condition evaluates to true.

```sema
if (score >= 50)
    show("Passed")
end
```

The condition must evaluate to a boolean.

### 7.2 Else Statement

The optional `else` branch executes when the `if` condition evaluates to false.

```sema
if (score >= 50)
    show("Passed")
else
    show("Failed")
end
```

### 7.3 Conditional Scope

Variables and constants declared in conditional branches are subject to branch-scope analysis.

A declaration is available after the conditional only when it is established in both branches.

This prevents code outside the conditional from referencing declarations that may not have been established along every branch.

## 8. Loops

### 8.1 Repeat Loop

The repeat loop executes a block a specified number of times.

```sema
repeat(5)
    show("Hello")
end
```

The count must be a non-negative integer.

### 8.2 While Loop

The while loop executes as long as its condition evaluates to true.

```sema
set(count, 1)

while (count <= 5)
    show(count)
    set(count, count + 1)
end
```

The condition must evaluate to a boolean.

### 8.3 Loop Scope

Variables declared only inside loop bodies are not made available after the loop through semantic scope analysis.

## 9. Functions

### 9.1 Function Definition

Functions are declared using `define()`.

```sema
define(greet, name)
    show(name)
end
```

Function parameters are comma-separated identifiers.

```sema
define(add, a, b)
    return(a + b)
end
```

Duplicate parameters are rejected.

### 9.2 Function Calls

Functions are called using their name and parentheses.

```sema
greet("Alex")
```

The number of supplied arguments must match the number of declared parameters.

Functions must be defined before they are called.

### 9.3 Return Statements

Functions return values using `return()`.

```sema
define(add, a, b)
    return(a + b)
end

set(result, add(10, 20))
```

A return statement outside a function is invalid.

A function used as an expression must return a value.

### 9.4 Function Scope

Function execution uses a local variable environment initialized from the caller's variables.

Parameters are added to that environment.

Changes to local variables do not update the caller's variable environment.

Constants cannot be modified through function execution.

### 9.5 Function Call Limits

The evaluator enforces a maximum function call depth of 100.

Programs exceeding this limit produce a runtime error.

## 10. Arrays

### 10.1 Array Literals

Arrays use square brackets with comma-separated expressions.

```sema
set(numbers, [10, 20, 30])
```

Empty arrays are supported.

```sema
set(items, [])
```

### 10.2 Array Indexing

Array indexing is zero-based.

```sema
show(numbers[0])
```

Indexes must evaluate to non-negative integers.

Out-of-range indexes produce runtime errors.

### 10.3 Array Assignment

Array elements can be updated using indexed `set()`.

```sema
set(numbers[0], 99)
```

### 10.4 Push

`push()` appends an element to an existing mutable array.

```sema
push(numbers, 40)
```

It requires exactly two arguments. Its first argument must be a direct array variable.

### 10.5 Remove

`remove()` removes an element at the specified index.

```sema
remove(numbers, 1)
```

It requires exactly two arguments. Its first argument must be a direct array variable.

The index must be valid and non-negative.

### 10.6 Length

`length()` returns the number of elements in an array.

```sema
show(length(numbers))
```

It requires exactly one array argument.

### 10.7 Array Mutability

Constant arrays cannot be modified through indexed assignment, `push()`, or `remove()`.

## 11. Movement Instructions

Movement instructions use `move()`.

```sema
move(up, 2)
move(right, 5)
move(down, 1)
move(left, 3)
```

Supported directions:

```text
up
down
left
right
```

The distance must be a non-negative integer.

Movement instructions generate structured execution events.

They do not independently render graphics or control a graphical environment. An external application can consume movement events to provide visual behavior.

## 12. Modules

### 12.1 Import Statements

Modules are imported using the `import` keyword.

```sema
import math
```

The module loader resolves imported modules and prepares their source for compilation.

### 12.2 Qualified Function Calls

Module functions are called using a qualified name.

```sema
math.add(10, 20)
```

The general syntax is:

```text
module.function(arguments)
```

### 12.3 Import Restrictions

- Modules must be imported before their functions are called.
- Imports are not permitted inside function bodies.
- Importing the same module more than once is rejected.
- Invalid imports produce semantic diagnostics.

### 12.4 Module Source Identity

RCompiler preserves file identity for named source groups.

Diagnostics originating in imported files can therefore identify the source file associated with the error when that information is available.

## 13. Execution Model

### 13.1 Evaluation

RCompiler evaluates validated statements and expressions.

The evaluator maintains:

- Variable environments
- Constant declarations
- Function definitions
- Array values
- Execution state
- Execution events

### 13.2 Execution Events

Execution produces structured events that can be consumed by external applications.

The current event model includes:

| Event | Description |
|---|---|
| `VariableCreated` | Variable declaration |
| `VariableUpdated` | Variable update |
| `Show` | Output operation |
| `ConditionEvaluated` | Conditional evaluation |
| `Move` | Movement instruction |
| `LoopStarted` | Repeat loop begins |
| `LoopIteration` | Repeat loop iteration |
| `LoopEnded` | Repeat loop finishes |
| `WhileStarted` | While loop begins |
| `WhileIteration` | While loop iteration |
| `WhileEnded` | While loop finishes |
| `FunctionDefined` | Function definition |
| `FunctionCalled` | Function invocation |
| `FunctionReturned` | Function returns a value |
| `FunctionEnded` | Function execution ends |

Execution events may include source locations.

### 13.3 Execution Limits

The evaluator enforces the following limits:

| Limit | Value |
|---|---:|
| Maximum execution steps | 100,000 |
| Maximum function call depth | 100 |

Programs exceeding these limits produce runtime errors.

## 14. Compiler Diagnostics

RCompiler provides structured diagnostics across compilation and runtime execution.

The compiler diagnostic pipeline handles lexical, syntax, semantic, module, and command-line errors. Runtime errors are exposed separately through the structured runtime evaluation API.

### 14.1 Diagnostic Structure

An internal diagnostic can contain:

- Diagnostic code
- Category
- Severity
- Human-readable message
- Suggested correction
- Source file
- Source location
- Source range
- Source line

Not every diagnostic contains every field. Available information depends on the diagnostic category and the point at which the error occurs.

### 14.2 Source Locations and Ranges

Source locations contain:

- Line number
- Column number

Source ranges contain:

- Start location
- End location

Ranges use an inclusive start and exclusive end.

The internal diagnostic model supports source ranges, allowing diagnostics to identify the source span associated with an error where range information is available.

### 14.3 Lexical Diagnostics

| Code | Description |
|---|---|
| `LEX001` | Unexpected character |
| `LEX002` | Unterminated string |
| `LEX003` | Unterminated multiline comment |
| `LEX004` | Invalid number |

### 14.4 Syntax Diagnostics

| Code | Description |
|---|---|
| `PAR001` | Unexpected statement syntax |
| `PAR002` | Missing closing parenthesis |
| `PAR003` | Missing closing square bracket |
| `PAR004` | Missing comma |
| `PAR005` | Expected identifier or other required name |
| `PAR006` | Invalid constant name |
| `PAR007` | Duplicate function parameter |
| `PAR008` | Missing block terminator |
| `PAR009` | Expected expression |
| `PAR010` | Trailing comma |

### 14.5 Semantic Diagnostics

| Code | Description |
|---|---|
| `SEM001` | Undefined variable |
| `SEM002` | Duplicate constant |
| `SEM003` | Constant name conflict |
| `SEM004` | Constant modification |
| `SEM005` | Undefined function |
| `SEM006` | Duplicate function |
| `SEM007` | Incorrect function argument count |
| `SEM008` | Return outside function |
| `SEM009` | Invalid built-in function usage |
| `SEM010` | Constant declaration inside function |
| `SEM011` | Invalid module import |

### 14.6 Runtime Diagnostics

| Code | Description |
|---|---|
| `RUN001` | Runtime execution error |

Runtime diagnostics are available through the library's structured runtime evaluation API.

The public `evaluate_with_diagnostics()` function returns either execution results or a structured `Diagnostic`.

Runtime diagnostics preserve the original source location when available.

### 14.7 Module and Command-Line Diagnostics

The dedicated diagnostics executable also reports module-loading and command-line errors.

| Code | Description |
|---|---|
| `MOD001` | Module loading error |
| `CLI001` | Missing input file |
| `CLI002` | Too many command-line arguments |
| `CLI003` | Unsupported source file extension |

These diagnostics are generated by the diagnostics executable when the corresponding module-loading or command-line operation fails.

### 14.8 JSON Diagnostics Interface

RCompiler provides a dedicated diagnostics executable that returns structured JSON for compilation diagnostics.

Example:

```powershell
cargo run --bin sema-diagnostics -- program.sm
```

A successful response resembles:

```json
{
  "success": true,
  "diagnostics": []
}
```

The response contains:

- `success`: whether compilation succeeded
- `diagnostics`: an array of diagnostic records

Each diagnostic record can contain:

```text
code
category
severity
message
suggestion
file
location
sourceLine
```

Field names use camelCase.

Source locations contain line and column information.

Although the internal diagnostic model supports source ranges, the current JSON interface does not expose them.

The diagnostics executable handles compilation diagnostics, module-loading errors, and command-line errors. It does not execute programs or report runtime execution errors.

Runtime diagnostics are available separately through the library's structured runtime evaluation API.

## 15. Compiler Architecture

RCompiler is organized into the following major components.

### 15.1 Lexer

Converts source text into tokens and tracks source locations, ranges, and source lines.

### 15.2 Parser

Converts tokens into structured statements and expressions, enforcing Sema grammar.

### 15.3 Semantic Analyzer

Checks language rules, including variable declarations, constants, function usage, control flow, built-ins, and imports.

### 15.4 Module Loader

Resolves imported modules and prepares named source groups while preserving source-file identity.

### 15.5 Evaluator

Executes statements and expressions, manages runtime values, and generates execution events.

### 15.6 Diagnostics

Provides structured compiler and runtime error information, including source locations and ranges where available.

### 15.7 Artifact System

Serializes compiled program artifacts for later execution.

## 16. Command-Line Interface

The primary executable is `sema`.

The examples below use the installed or available `sema` command. When running directly from the RCompiler development project, prefix these commands with:

```powershell
cargo run --bin sema --
```

### 16.1 Run

```powershell
sema run program.sm
```

Executes a Sema source file.

The command also supports compiled `.sema` artifacts.

Development-project equivalent:

```powershell
cargo run --bin sema -- run program.sm
```

### 16.2 Check

```powershell
sema check program.sm
```

Validates a source file without executing it.

Development-project equivalent:

```powershell
cargo run --bin sema -- check program.sm
```

### 16.3 Build

```powershell
sema build program.sm
```

Compiles a source file into a `.sema` artifact.

Development-project equivalent:

```powershell
cargo run --bin sema -- build program.sm
```

### 16.4 Compiled Artifacts

Compiled artifacts use the `.sema` extension.

RCompiler currently serializes compiled artifacts as JSON containing the compiled statement representation and artifact format version.

These artifacts are not native machine code or independently executable binaries. They are loaded by RCompiler for execution.

A compiled artifact can be executed with:

```powershell
sema run program.sema
```

Development-project equivalent:

```powershell
cargo run --bin sema -- run program.sema
```

The `check` and `build` commands accept `.sm` source files.

## 17. Language Grammar Overview

The following is a simplified grammar overview of the current language syntax.

```text
program          = { statement } ;

statement        = variable_declaration
                 | constant_declaration
                 | output_statement
                 | movement_statement
                 | if_statement
                 | repeat_statement
                 | while_statement
                 | function_definition
                 | function_call
                 | return_statement
                 | import_statement
                 | array_assignment ;

variable_declaration
                 = "set" "(" identifier "," expression ")" ;

constant_declaration
                 = "const" "(" constant_name "," expression ")" ;

output_statement = "show" "(" expression ")" ;

movement_statement
                 = "move" "(" direction "," expression ")" ;

if_statement     = "if" "(" expression ")" block
                   [ "else" block ] "end" ;

repeat_statement = "repeat" "(" expression ")" block "end" ;

while_statement  = "while" "(" expression ")" block "end" ;

function_definition
                 = "define" "(" identifier
                   [ "," identifier { "," identifier } ]
                   ")" block "end" ;

return_statement = "return" "(" expression ")" ;

import_statement = "import" identifier ;

function_call    = identifier "(" [ arguments ] ")"
                 | identifier "." identifier
                   "(" [ arguments ] ")" ;

array_assignment = "set" "(" identifier "["
                   expression "]" "," expression ")" ;

arguments        = expression { "," expression } ;

array_literal    = "[" [ arguments ] "]" ;
```

This grammar is an overview, not a complete formal description of every parser production and expression rule.

## 18. Implementation Status and Compatibility

This specification describes the current implementation associated with RCompiler 0.1.0.

Implemented capabilities include:

- Lexical analysis
- Syntax analysis
- Semantic analysis
- Variables and constants
- Arithmetic and logical expressions
- Conditional statements
- Repeat and while loops
- Functions and return values
- Arrays and array operations
- Module imports and qualified calls
- Movement instructions
- Structured execution events
- Structured compiler diagnostics
- Structured runtime diagnostics
- Source locations and ranges in the internal diagnostic model
- File identity in diagnostics where available
- Source execution
- Compiled `.sema` artifacts
- JSON compilation diagnostics output

Sema is actively developed. Syntax, semantics, diagnostics, and artifact formats may change as implementation progresses.

## 19. Future Development

Potential future areas include:

- Expanded type system
- Improved debugging capabilities
- More built-in functions
- Additional control-flow features
- Expanded module system
- Improved artifact format and compatibility guarantees
- Interactive visual execution
- Additional developer tooling

These are development goals and should not be interpreted as currently implemented language features.

## 20. Specification Summary

Sema is a readable, beginner-friendly programming language implemented by RCompiler.

Its current implementation provides:

- Structured source syntax
- Variables and constants
- Four basic value types
- Arithmetic, comparison, and logical expressions
- Conditional statements and loops
- Functions and return values
- Arrays and built-in array operations
- Module imports
- Movement instructions
- Structured execution events
- Compiler and runtime diagnostics
- Source locations and ranges in the internal diagnostic model
- Compiled program artifacts

This document is intended to remain aligned with the actual RCompiler implementation as the project develops.

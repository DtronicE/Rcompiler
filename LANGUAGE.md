# Sema Language — Language Specification

**Version:** 0.1.0  
**Status:** Initial design

## 1. Introduction

Sema is a beginner-friendly programming language designed to make learning programming intuitive, readable, and enjoyable.

Its syntax aims to feel close to everyday language while retaining the structure and capabilities of a real programming language.

## 2. Design Principles

- Readable and beginner-friendly syntax.
- Simple and consistent language rules.
- Minimal unnecessary punctuation.
- Clear and helpful error messages.
- Suitable for visual programming education.

## 3. First Language Features

The initial version of Sema will support:

1. Displaying text and values.
2. Creating and updating variables.
3. Performing arithmetic.
4. Moving a character in four directions.
5. Repeating instructions using loops.
6. Using variables in expressions.

## 4. Character Movement

Sema uses direction-based movement.

The `move` command instructs the character to move a specified
number of grid tiles in a direction.

Supported directions:

- `up`
- `down`
- `left`
- `right`

Examples:

```sema
move up 2
move right 4
move down 1
move left 3
## 4. Displaying Output

The `show` command displays text or a value.

Example:

```sema
show "Hello, world!"
show 100
```

## 5. Variables

The `set` command creates a variable or updates its value.

Example:

```sema
set score to 100
set player_name to "Alex"

show score
show player_name
```

Variable names may contain letters, numbers, and underscores. They must not begin with a number.

## 6. Arithmetic

Sema supports these arithmetic operators:

| Operator | Meaning |
|---|---|
| `+` | Addition |
| `-` | Subtraction |
| `*` | Multiplication |
| `/` | Division |

Example:

```sema
set total to 10 + 20
show total
```

## 7. Example Program

```sema
show "Welcome to Sema!"

set score to 100
set bonus to 25
set total to score + bonus

show total
```

Expected output:

```text
Welcome to Sema!
125
```

## 8. Future Features

These features are planned but are not yet implemented:

- Comparisons and conditions.
- Repetition and loops.
- Functions.
- Events and interactions.
- Game objects and movement.
- Visual programming integration.

## 9. Development Philosophy

Sema should make programming concepts easier to understand without hiding the fundamental ideas behind programming.

The language will grow gradually, with each feature designed to be understandable to beginners.

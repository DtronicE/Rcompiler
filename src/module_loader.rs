use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::lexer::{LexicalError, tokenize_with_diagnostics};
use crate::parser::{Expr, ParserError, Statement, parse_with_diagnostics};

pub struct SemanticSourceGroup {
    pub path: PathBuf,
    pub statements: Vec<Statement>,
    pub source_lines: Vec<String>,
}

pub struct LoadedProgram {
    pub imports: Vec<Statement>,
    pub statements: Vec<Statement>,
    pub semantic_groups: Vec<SemanticSourceGroup>,
}

#[derive(Debug)]
pub enum ModuleLoadError {
    Lexical { path: PathBuf, error: LexicalError },
    Syntax { path: PathBuf, error: ParserError },
    Module(String),
}

impl fmt::Display for ModuleLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lexical { path, error } => {
                write!(
                    formatter,
                    "Lexical error in '{}': {}",
                    path.display(),
                    error
                )
            }
            Self::Syntax { path, error } => {
                write!(formatter, "Syntax error in '{}': {}", path.display(), error)
            }
            Self::Module(message) => write!(formatter, "{}", message),
        }
    }
}

impl std::error::Error for ModuleLoadError {}

pub fn load_file(path: impl AsRef<Path>) -> Result<LoadedProgram, String> {
    load_file_with_diagnostics(path).map_err(|error| error.to_string())
}

pub fn load_file_with_diagnostics(
    path: impl AsRef<Path>,
) -> Result<LoadedProgram, ModuleLoadError> {
    let mut loader = ModuleLoader {
        loaded: HashSet::new(),
        active: Vec::new(),
        module_paths: HashMap::new(),
        modules: Vec::new(),
        imports: Vec::new(),
        imported_names: HashSet::new(),
    };

    let (root, root_source_lines, root_path) = loader.load_module(path.as_ref(), None)?;

    let mut statements = Vec::new();
    let mut semantic_groups = Vec::new();

    for (_, module_statements, source_lines, module_path) in loader.modules {
        statements.extend(module_statements.clone());

        semantic_groups.push(SemanticSourceGroup {
            path: module_path,
            statements: module_statements,
            source_lines,
        });
    }

    statements.extend(root.clone());

    semantic_groups.push(SemanticSourceGroup {
        path: root_path,
        statements: root,
        source_lines: root_source_lines,
    });

    Ok(LoadedProgram {
        imports: loader.imports,
        statements,
        semantic_groups,
    })
}

struct ModuleLoader {
    loaded: HashSet<PathBuf>,
    active: Vec<PathBuf>,
    module_paths: HashMap<String, PathBuf>,
    modules: Vec<(String, Vec<Statement>, Vec<String>, PathBuf)>,
    imports: Vec<Statement>,
    imported_names: HashSet<String>,
}

impl ModuleLoader {
    fn load_module(
        &mut self,
        path: &Path,
        module_name: Option<&str>,
    ) -> Result<(Vec<Statement>, Vec<String>, PathBuf), ModuleLoadError> {
        let canonical = fs::canonicalize(path).map_err(|error| {
            ModuleLoadError::Module(format!("Cannot open '{}': {}", path.display(), error))
        })?;

        if self.active.contains(&canonical) {
            return Err(ModuleLoadError::Module(format!(
                "Circular module dependency detected at '{}'",
                canonical.display()
            )));
        }

        if self.loaded.contains(&canonical) {
            return Ok((Vec::new(), Vec::new(), canonical));
        }

        if let Some(name) = module_name {
            if let Some(existing) = self.module_paths.get(name) {
                if existing != &canonical {
                    return Err(ModuleLoadError::Module(format!(
                        "Module name '{}' refers to multiple files",
                        name
                    )));
                }
            } else {
                self.module_paths
                    .insert(name.to_string(), canonical.clone());
            }
        }

        self.active.push(canonical.clone());

        let result = self.load_module_contents(&canonical, module_name);

        self.active.pop();

        let (statements, source_lines) = result?;

        self.loaded.insert(canonical.clone());

        Ok((statements, source_lines, canonical))
    }

    fn load_module_contents(
        &mut self,
        path: &Path,
        module_name: Option<&str>,
    ) -> Result<(Vec<Statement>, Vec<String>), ModuleLoadError> {
        let source = fs::read_to_string(path).map_err(|error| {
            ModuleLoadError::Module(format!("Cannot read '{}': {}", path.display(), error))
        })?;

        let source_lines: Vec<String> = source.lines().map(str::to_string).collect();

        let tokens =
            tokenize_with_diagnostics(&source).map_err(|error| ModuleLoadError::Lexical {
                path: path.to_path_buf(),
                error,
            })?;

        let parsed = parse_with_diagnostics(&tokens).map_err(|error| ModuleLoadError::Syntax {
            path: path.to_path_buf(),
            error,
        })?;

        let mut dependencies = Vec::new();
        let mut functions = Vec::new();
        let mut root_statements = Vec::new();

        for statement in parsed {
            if let Some(module) = imported_module(&statement) {
                dependencies.push(module.to_string());
                continue;
            }

            if is_function_definition(&statement) {
                if module_name.is_some() {
                    functions.push(statement);
                } else {
                    root_statements.push(statement);
                }

                continue;
            }

            if let Some(name) = module_name {
                return Err(ModuleLoadError::Module(format!(
                    "Module '{}' may contain only imports and function definitions",
                    name
                )));
            }

            root_statements.push(statement);
        }

        for dependency in dependencies {
            let dependency_path = resolve_module(path, &dependency)?;

            if self.imported_names.insert(dependency.clone()) {
                self.imports.push(Statement::Import {
                    module: dependency.clone(),
                });
            }

            self.load_module(&dependency_path, Some(&dependency))?;
        }

        if let Some(name) = module_name {
            let qualified = functions
                .into_iter()
                .map(|statement| qualify_statement(statement, name))
                .collect();

            self.modules.push((
                name.to_string(),
                qualified,
                source_lines.clone(),
                path.to_path_buf(),
            ));
        }

        Ok((root_statements, source_lines))
    }
}

fn imported_module(statement: &Statement) -> Option<&str> {
    match statement {
        Statement::Import { module } => Some(module),
        Statement::Located { statement, .. } => imported_module(statement),
        _ => None,
    }
}

fn is_function_definition(statement: &Statement) -> bool {
    match statement {
        Statement::FunctionDefinition { .. } => true,
        Statement::Located { statement, .. } => is_function_definition(statement),
        _ => false,
    }
}

fn resolve_module(importer: &Path, module: &str) -> Result<PathBuf, ModuleLoadError> {
    if !is_valid_module_name(module) {
        return Err(ModuleLoadError::Module(format!(
            "Invalid module name '{}'",
            module
        )));
    }

    let parent = importer.parent().unwrap_or_else(|| Path::new("."));

    let sibling = parent.join(format!("{}.sm", module));

    if sibling.is_file() {
        return Ok(sibling);
    }

    let modules_directory = parent.join("modules").join(format!("{}.sm", module));

    if modules_directory.is_file() {
        return Ok(modules_directory);
    }

    Err(ModuleLoadError::Module(format!(
        "Module '{}' was not found. Searched '{}' and '{}'",
        module,
        sibling.display(),
        modules_directory.display()
    )))
}

fn is_valid_module_name(name: &str) -> bool {
    let mut chars = name.chars();

    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn qualify_statement(statement: Statement, module: &str) -> Statement {
    match statement {
        Statement::Located {
            statement,
            location,
            range,
        } => Statement::Located {
            statement: Box::new(qualify_statement(*statement, module)),
            location,
            range,
        },

        Statement::FunctionDefinition {
            name,
            name_range,
            parameters,
            body,
        } => Statement::FunctionDefinition {
            name: format!("{}.{}", module, name),
            name_range,
            parameters,
            body: body
                .into_iter()
                .map(|statement| qualify_statement(statement, module))
                .collect(),
        },

        Statement::FunctionCall { name, arguments } => Statement::FunctionCall {
            name: qualify_name(name, module),
            arguments: arguments
                .into_iter()
                .map(|argument| qualify_expression(argument, module))
                .collect(),
        },

        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => Statement::If {
            condition: qualify_expression(condition, module),
            then_branch: then_branch
                .into_iter()
                .map(|statement| qualify_statement(statement, module))
                .collect(),
            else_branch: else_branch
                .into_iter()
                .map(|statement| qualify_statement(statement, module))
                .collect(),
        },

        Statement::Repeat { count, body } => Statement::Repeat {
            count: qualify_expression(count, module),
            body: body
                .into_iter()
                .map(|statement| qualify_statement(statement, module))
                .collect(),
        },

        Statement::While { condition, body } => Statement::While {
            condition: qualify_expression(condition, module),
            body: body
                .into_iter()
                .map(|statement| qualify_statement(statement, module))
                .collect(),
        },

        Statement::Set {
            name,
            name_range,
            value,
        } => Statement::Set {
            name,
            name_range,
            value: qualify_expression(value, module),
        },

        Statement::Const {
            name,
            name_range,
            value,
        } => Statement::Const {
            name,
            name_range,
            value: qualify_expression(value, module),
        },

        Statement::SetIndex {
            name,
            name_range,
            index,
            value,
        } => Statement::SetIndex {
            name,
            name_range,
            index: qualify_expression(index, module),
            value: qualify_expression(value, module),
        },

        Statement::Show(expression) => Statement::Show(qualify_expression(expression, module)),

        Statement::Move {
            direction,
            distance,
        } => Statement::Move {
            direction: qualify_expression(direction, module),
            distance: qualify_expression(distance, module),
        },

        Statement::Return(expression) => Statement::Return(qualify_expression(expression, module)),

        other => other,
    }
}

fn qualify_expression(expression: Expr, module: &str) -> Expr {
    match expression {
        Expr::Located {
            expression,
            location,
            range,
        } => Expr::Located {
            expression: Box::new(qualify_expression(*expression, module)),
            location,
            range,
        },

        Expr::FunctionCall { name, arguments } => Expr::FunctionCall {
            name: qualify_name(name, module),
            arguments: arguments
                .into_iter()
                .map(|argument| qualify_expression(argument, module))
                .collect(),
        },

        Expr::Array(elements) => Expr::Array(
            elements
                .into_iter()
                .map(|element| qualify_expression(element, module))
                .collect(),
        ),

        Expr::Index { array, index } => Expr::Index {
            array: Box::new(qualify_expression(*array, module)),
            index: Box::new(qualify_expression(*index, module)),
        },

        Expr::Binary {
            left,
            operator,
            right,
        } => Expr::Binary {
            left: Box::new(qualify_expression(*left, module)),
            operator,
            right: Box::new(qualify_expression(*right, module)),
        },

        Expr::Compare {
            left,
            operator,
            right,
        } => Expr::Compare {
            left: Box::new(qualify_expression(*left, module)),
            operator,
            right: Box::new(qualify_expression(*right, module)),
        },

        Expr::Logical {
            left,
            operator,
            right,
        } => Expr::Logical {
            left: Box::new(qualify_expression(*left, module)),
            operator,
            right: Box::new(qualify_expression(*right, module)),
        },

        Expr::Not(expression) => Expr::Not(Box::new(qualify_expression(*expression, module))),

        other => other,
    }
}

fn qualify_name(name: String, module: &str) -> String {
    if name.contains('.') || matches!(name.as_str(), "length" | "push" | "remove") {
        name
    } else {
        format!("{}.{}", module, name)
    }
}

use std::collections::{HashMap, HashSet};

use crate::diagnostics::{Diagnostic, DiagnosticSeverity, SourceRange};
use crate::lexer::SourceLocation;
use crate::module_loader::SemanticSourceGroup;
use crate::parser::{Expr, Statement};

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticErrorKind {
    UndefinedVariable,
    DuplicateConstant,
    ConstantNameConflict,
    ConstantModification,
    UndefinedFunction,
    DuplicateFunction,
    WrongArgumentCount,
    ReturnOutsideFunction,
    InvalidBuiltinUsage,
    ConstantDeclarationInFunction,
    InvalidImport,
}

impl SemanticErrorKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UndefinedVariable => "SEM001",
            Self::DuplicateConstant => "SEM002",
            Self::ConstantNameConflict => "SEM003",
            Self::ConstantModification => "SEM004",
            Self::UndefinedFunction => "SEM005",
            Self::DuplicateFunction => "SEM006",
            Self::WrongArgumentCount => "SEM007",
            Self::ReturnOutsideFunction => "SEM008",
            Self::InvalidBuiltinUsage => "SEM009",
            Self::ConstantDeclarationInFunction => "SEM010",
            Self::InvalidImport => "SEM011",
        }
    }

    pub fn category(&self) -> &'static str {
        match self {
            Self::UndefinedVariable => "VARIABLE",
            Self::DuplicateConstant
            | Self::ConstantNameConflict
            | Self::ConstantModification
            | Self::ConstantDeclarationInFunction => "CONSTANT",
            Self::UndefinedFunction | Self::DuplicateFunction | Self::WrongArgumentCount => {
                "FUNCTION"
            }
            Self::ReturnOutsideFunction => "CONTROL_FLOW",
            Self::InvalidBuiltinUsage => "BUILTIN",
            Self::InvalidImport => "MODULE",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticError {
    pub kind: SemanticErrorKind,
    pub code: String,
    pub category: String,
    pub message: String,
    pub suggestion: String,
    pub file: Option<String>,
    pub location: Option<SourceLocation>,
    pub range: Option<SourceRange>,
    pub source_line: Option<String>,
}

impl SemanticError {
    pub fn diagnostic(&self) -> Diagnostic {
        let mut diagnostic = Diagnostic::new(
            self.code.clone(),
            self.category.clone(),
            DiagnosticSeverity::Error,
            self.message.clone(),
            self.suggestion.clone(),
            self.location.clone(),
        );

        if let Some(file) = &self.file {
            diagnostic = diagnostic.with_file(file.clone());
        }

        if let Some(range) = &self.range {
            diagnostic = diagnostic.with_range(range.clone());
        }

        if let Some(source_line) = &self.source_line {
            diagnostic = diagnostic.with_source_line(source_line.clone());
        }

        diagnostic
    }
}

impl From<&SemanticError> for Diagnostic {
    fn from(error: &SemanticError) -> Self {
        error.diagnostic()
    }
}

#[derive(Clone, Default)]
struct Scope {
    variables: HashSet<String>,
    constants: HashSet<String>,
    rejected_constants: HashSet<String>,
}

#[derive(Clone)]
struct PendingFunction {
    name: String,
    parameters: Vec<String>,
    body: Vec<Statement>,
    location: Option<SourceLocation>,
    name_range: Option<SourceRange>,
    source_lines: Vec<String>,
    file: Option<String>,
}

struct Analyzer {
    functions: HashMap<String, usize>,
    imported_modules: HashSet<String>,
    pending_functions: Vec<PendingFunction>,
    errors: Vec<SemanticError>,
    source_lines: Vec<String>,
    current_file: Option<String>,
}

impl Analyzer {
    fn new() -> Self {
        Self {
            functions: HashMap::new(),
            imported_modules: HashSet::new(),
            pending_functions: Vec::new(),
            errors: Vec::new(),
            source_lines: Vec::new(),
            current_file: None,
        }
    }

    fn source_line(&self, location: &Option<SourceLocation>) -> Option<String> {
        let line = location.as_ref()?.line;

        if line == 0 {
            return None;
        }

        self.source_lines.get(line - 1).cloned()
    }

    fn report_with_range(
        &mut self,
        kind: SemanticErrorKind,
        message: String,
        suggestion: String,
        location: Option<SourceLocation>,
        range: Option<SourceRange>,
    ) {
        let location = range
            .as_ref()
            .map(|source_range| source_range.start.clone())
            .or(location);

        let source_line = self.source_line(&location);

        self.errors.push(SemanticError {
            code: kind.code().to_string(),
            category: kind.category().to_string(),
            kind,
            message,
            suggestion,
            file: self.current_file.clone(),
            location,
            range,
            source_line,
        });
    }

    fn report_at_expression(
        &mut self,
        kind: SemanticErrorKind,
        message: String,
        suggestion: String,
        expression: &Expr,
    ) {
        let (location, range) = Self::expression_span(expression);

        self.report_with_range(kind, message, suggestion, location, range);
    }

    fn expression_span(expression: &Expr) -> (Option<SourceLocation>, Option<SourceRange>) {
        match expression {
            Expr::Located {
                location, range, ..
            } => (Some(location.clone()), Some(range.clone())),

            Expr::Index { array, .. } => Self::expression_span(array),

            Expr::Binary { left, .. } | Expr::Compare { left, .. } | Expr::Logical { left, .. } => {
                Self::expression_span(left)
            }

            Expr::Not(inner) => Self::expression_span(inner),

            Expr::FunctionCall { arguments, .. } | Expr::Array(arguments) => arguments
                .first()
                .map(Self::expression_span)
                .unwrap_or((None, None)),

            _ => (None, None),
        }
    }

    fn expression_location(expression: &Expr) -> Option<SourceLocation> {
        Self::expression_span(expression).0
    }

    fn unwrap_expression(expression: &Expr) -> &Expr {
        match expression {
            Expr::Located { expression, .. } => Self::unwrap_expression(expression),
            other => other,
        }
    }

    fn analyze_block(
        &mut self,
        statements: &[Statement],
        scope: &mut Scope,
        inside_function: bool,
    ) {
        for statement in statements {
            match statement {
                Statement::Located {
                    statement,
                    location,
                    range,
                } => {
                    self.analyze_statement(
                        statement,
                        scope,
                        inside_function,
                        Some(location.clone()),
                        Some(range.clone()),
                    );
                }
                other => {
                    self.analyze_statement(other, scope, inside_function, None, None);
                }
            }
        }
    }

    fn analyze_statement(
        &mut self,
        statement: &Statement,
        scope: &mut Scope,
        inside_function: bool,
        statement_location: Option<SourceLocation>,
        statement_range: Option<SourceRange>,
    ) {
        match statement {
            Statement::Located {
                statement,
                location,
                range,
            } => {
                self.analyze_statement(
                    statement,
                    scope,
                    inside_function,
                    Some(location.clone()),
                    Some(range.clone()),
                );
            }

            Statement::Import { module } => {
                if inside_function {
                    self.report_with_range(
                        SemanticErrorKind::InvalidImport,
                        format!("Module '{}' cannot be imported inside a function.", module),
                        "Move this import to the top level of the program.".to_string(),
                        statement_location,
                        statement_range,
                    );
                } else if !self.imported_modules.insert(module.clone()) {
                    self.report_with_range(
                        SemanticErrorKind::InvalidImport,
                        format!("Module '{}' has already been imported.", module),
                        "Import each module only once.".to_string(),
                        statement_location,
                        statement_range,
                    );
                }
            }

            Statement::Set {
                name,
                name_range,
                value,
            } => {
                self.check_expression(value, scope);

                if scope.constants.contains(name) {
                    self.report_with_range(
                        SemanticErrorKind::ConstantModification,
                        format!(
                            "Cannot modify constant '{}'. Constants are immutable.",
                            name
                        ),
                        "Use a different variable name if you need a value that can change."
                            .to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                } else {
                    scope.rejected_constants.remove(name);
                    scope.variables.insert(name.clone());
                }
            }

            Statement::Const {
                name,
                name_range,
                value,
            } => {
                self.check_expression(value, scope);

                if inside_function {
                    self.report_with_range(
                        SemanticErrorKind::ConstantDeclarationInFunction,
                        format!("Constant '{}' cannot be declared inside a function.", name),
                        "Declare this constant at the top level of your Sema program.".to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );

                    scope.rejected_constants.insert(name.clone());
                } else if scope.constants.contains(name) {
                    self.report_with_range(
                        SemanticErrorKind::DuplicateConstant,
                        format!("Constant '{}' has already been declared.", name),
                        "Choose another constant name. Constants cannot be declared twice."
                            .to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                } else if scope.variables.contains(name) {
                    self.report_with_range(
                        SemanticErrorKind::ConstantNameConflict,
                        format!(
                            "Cannot declare constant '{}': a variable with this name already exists.",
                            name
                        ),
                        "Choose a different name for the constant.".to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                } else {
                    scope.rejected_constants.remove(name);
                    scope.variables.insert(name.clone());
                    scope.constants.insert(name.clone());
                }
            }

            Statement::SetIndex {
                name,
                name_range,
                index,
                value,
            } => {
                if !scope.variables.contains(name) {
                    self.report_with_range(
                        SemanticErrorKind::UndefinedVariable,
                        format!("Undefined variable: '{}'.", name),
                        format!("Create the array first using set({}, [...]).", name),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                }

                if scope.constants.contains(name) {
                    self.report_with_range(
                        SemanticErrorKind::ConstantModification,
                        format!("Cannot modify array '{}': it is a constant.", name),
                        "Constants cannot be changed. Use a mutable array instead.".to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                }

                self.check_expression(index, scope);
                self.check_expression(value, scope);
            }

            Statement::Show(expression) => {
                self.check_expression(expression, scope);
            }

            Statement::Move {
                direction,
                distance,
            } => {
                self.check_expression(direction, scope);
                self.check_expression(distance, scope);
            }

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.check_expression(condition, scope);

                let original_scope = scope.clone();

                let mut then_scope = original_scope.clone();
                self.analyze_block(then_branch, &mut then_scope, inside_function);

                let mut else_scope = original_scope.clone();
                self.analyze_block(else_branch, &mut else_scope, inside_function);

                scope.variables = then_scope
                    .variables
                    .intersection(&else_scope.variables)
                    .cloned()
                    .collect();

                scope.constants = then_scope
                    .constants
                    .intersection(&else_scope.constants)
                    .cloned()
                    .collect();

                scope.rejected_constants = then_scope
                    .rejected_constants
                    .union(&else_scope.rejected_constants)
                    .cloned()
                    .collect();
            }

            Statement::Repeat { count, body } => {
                self.check_expression(count, scope);

                let mut loop_scope = scope.clone();
                self.analyze_block(body, &mut loop_scope, inside_function);
            }

            Statement::While { condition, body } => {
                self.check_expression(condition, scope);

                let mut loop_scope = scope.clone();
                self.analyze_block(body, &mut loop_scope, inside_function);
            }

            Statement::FunctionDefinition {
                name,
                name_range,
                parameters,
                body,
            } => {
                if self.functions.contains_key(name) {
                    self.report_with_range(
                        SemanticErrorKind::DuplicateFunction,
                        format!("Function '{}' is already defined.", name),
                        "Give each function a unique name.".to_string(),
                        Some(name_range.start.clone()),
                        Some(name_range.clone()),
                    );
                } else {
                    self.functions.insert(name.clone(), parameters.len());

                    self.pending_functions.push(PendingFunction {
                        name: name.clone(),
                        parameters: parameters.clone(),
                        body: body.clone(),
                        location: statement_location,
                        name_range: Some(name_range.clone()),
                        source_lines: self.source_lines.clone(),
                        file: self.current_file.clone(),
                    });
                }
            }

            Statement::FunctionCall { name, arguments } => {
                self.check_statement_call(
                    name,
                    arguments,
                    scope,
                    statement_location,
                    statement_range,
                );
            }

            Statement::Return(expression) => {
                if !inside_function {
                    self.report_with_range(
                        SemanticErrorKind::ReturnOutsideFunction,
                        "Return statements can only be used inside functions.".to_string(),
                        "Move this return statement inside a function declared with define()."
                            .to_string(),
                        statement_location,
                        statement_range,
                    );
                }

                self.check_expression(expression, scope);
            }
        }
    }

    fn check_statement_call(
        &mut self,
        name: &str,
        arguments: &[Expr],
        scope: &Scope,
        statement_location: Option<SourceLocation>,
        statement_range: Option<SourceRange>,
    ) {
        match name {
            "push" | "remove" => {
                if arguments.len() != 2 {
                    self.report_with_range(
                        SemanticErrorKind::InvalidBuiltinUsage,
                        format!("{}() expects exactly 2 arguments.", name),
                        format!("Use {}(array_name, value_or_index).", name),
                        statement_location
                            .or_else(|| arguments.first().and_then(Self::expression_location)),
                        statement_range,
                    );

                    for argument in arguments {
                        self.check_expression(argument, scope);
                    }

                    return;
                }

                let first_argument = Self::unwrap_expression(&arguments[0]);

                if let Expr::Variable(array_name) = first_argument {
                    if !scope.variables.contains(array_name)
                        && !scope.rejected_constants.contains(array_name)
                    {
                        self.report_at_expression(
                            SemanticErrorKind::UndefinedVariable,
                            format!("Undefined variable: '{}'.", array_name),
                            format!("Create the array first using set({}, [...]).", array_name),
                            &arguments[0],
                        );
                    }

                    if scope.constants.contains(array_name) {
                        self.report_at_expression(
                            SemanticErrorKind::ConstantModification,
                            format!("Cannot modify array '{}': it is a constant.", array_name),
                            "Use a mutable array if you need to add or remove elements."
                                .to_string(),
                            &arguments[0],
                        );
                    }
                } else {
                    self.report_at_expression(
                        SemanticErrorKind::InvalidBuiltinUsage,
                        format!(
                            "The first argument of {}() must be an array variable.",
                            name
                        ),
                        format!(
                            "Pass an array variable directly, for example {}(inventory, value).",
                            name
                        ),
                        &arguments[0],
                    );

                    self.check_expression(&arguments[0], scope);
                }

                self.check_expression(&arguments[1], scope);
            }

            _ => {
                for argument in arguments {
                    self.check_expression(argument, scope);
                }

                self.check_function_call(
                    name,
                    arguments.len(),
                    statement_location
                        .or_else(|| arguments.first().and_then(Self::expression_location)),
                    statement_range,
                );
            }
        }
    }

    fn check_function_call(
        &mut self,
        name: &str,
        argument_count: usize,
        location: Option<SourceLocation>,
        range: Option<SourceRange>,
    ) {
        if let Some((module, _function)) = name.split_once('.')
            && !self.imported_modules.contains(module)
        {
            self.report_with_range(
                SemanticErrorKind::UndefinedFunction,
                format!("Module '{}' has not been imported.", module),
                format!("Add `import {}` before using this function.", module),
                location,
                range,
            );
            return;
        }

        match self.functions.get(name).copied() {
            Some(expected_count) => {
                if expected_count != argument_count {
                    self.report_with_range(
                        SemanticErrorKind::WrongArgumentCount,
                        format!(
                            "Function '{}' expects {} argument(s), but received {}.",
                            name, expected_count, argument_count
                        ),
                        format!(
                            "Provide exactly {} argument(s) when calling {}().",
                            expected_count, name
                        ),
                        location,
                        range,
                    );
                }
            }

            None => {
                self.report_with_range(
                    SemanticErrorKind::UndefinedFunction,
                    format!("Function '{}' is not defined.", name),
                    format!(
                        "Define the function using define({}, ...) before calling it.",
                        name
                    ),
                    location,
                    range,
                );
            }
        }
    }

    fn check_expression(&mut self, expression: &Expr, scope: &Scope) {
        self.check_expression_at(expression, scope, None, None);
    }

    fn check_expression_at(
        &mut self,
        expression: &Expr,
        scope: &Scope,
        inherited_location: Option<SourceLocation>,
        inherited_range: Option<SourceRange>,
    ) {
        match expression {
            Expr::Located {
                expression,
                location,
                range,
            } => {
                self.check_expression_at(
                    expression,
                    scope,
                    Some(location.clone()),
                    Some(range.clone()),
                );
            }

            Expr::Number(_) | Expr::String(_) | Expr::Boolean(_) => {}

            Expr::Variable(name) => {
                if !scope.variables.contains(name)
                    && !scope.rejected_constants.contains(name)
                    && !matches!(name.as_str(), "up" | "down" | "left" | "right")
                {
                    self.report_with_range(
                        SemanticErrorKind::UndefinedVariable,
                        format!("Undefined variable: '{}'.", name),
                        format!(
                            "Create this variable before using it. Example: set({}, 0).",
                            name
                        ),
                        inherited_location,
                        inherited_range,
                    );
                }
            }

            Expr::Array(elements) => {
                for element in elements {
                    self.check_expression_at(
                        element,
                        scope,
                        inherited_location.clone(),
                        inherited_range.clone(),
                    );
                }
            }

            Expr::Index { array, index } => {
                self.check_expression_at(
                    array,
                    scope,
                    inherited_location.clone(),
                    inherited_range.clone(),
                );
                self.check_expression_at(index, scope, inherited_location, inherited_range);
            }

            Expr::Binary { left, right, .. }
            | Expr::Compare { left, right, .. }
            | Expr::Logical { left, right, .. } => {
                self.check_expression_at(
                    left,
                    scope,
                    inherited_location.clone(),
                    inherited_range.clone(),
                );
                self.check_expression_at(right, scope, inherited_location, inherited_range);
            }

            Expr::Not(inner) => {
                self.check_expression_at(inner, scope, inherited_location, inherited_range);
            }

            Expr::FunctionCall { name, arguments } => {
                for argument in arguments {
                    self.check_expression_at(
                        argument,
                        scope,
                        inherited_location.clone(),
                        inherited_range.clone(),
                    );
                }

                match name.as_str() {
                    "length" => {
                        if arguments.len() != 1 {
                            self.report_with_range(
                                SemanticErrorKind::InvalidBuiltinUsage,
                                "length() expects exactly 1 argument.".to_string(),
                                "Use length(array_name) to get the number of elements.".to_string(),
                                inherited_location,
                                inherited_range,
                            );
                        }
                    }

                    "push" | "remove" => {
                        self.report_with_range(
                            SemanticErrorKind::InvalidBuiltinUsage,
                            format!(
                                "{}() is a statement operation and cannot be used as an expression.",
                                name
                            ),
                            format!(
                                "Use {}() as a standalone statement instead.",
                                name
                            ),
                            inherited_location,
                            inherited_range,
                        );
                    }

                    _ => {
                        self.check_function_call(
                            name,
                            arguments.len(),
                            inherited_location,
                            inherited_range,
                        );
                    }
                }
            }
        }
    }
}

fn analyze_groups(
    imports: &[Statement],
    groups: &[(Vec<Statement>, Vec<String>, Option<String>)],
) -> Result<(), Vec<SemanticError>> {
    let mut analyzer = Analyzer::new();
    let mut global_scope = Scope::default();

    analyzer.source_lines.clear();
    analyzer.current_file = None;
    analyzer.analyze_block(imports, &mut global_scope, false);

    for (statements, source_lines, file) in groups {
        analyzer.source_lines = source_lines.clone();
        analyzer.current_file = file.clone();
        analyzer.analyze_block(statements, &mut global_scope, false);
    }

    let mut function_index = 0;

    while function_index < analyzer.pending_functions.len() {
        let function = analyzer.pending_functions[function_index].clone();

        analyzer.source_lines = function.source_lines.clone();
        analyzer.current_file = function.file.clone();

        let mut function_scope = global_scope.clone();

        for parameter in &function.parameters {
            if function_scope.constants.contains(parameter) {
                analyzer.report_with_range(
                    SemanticErrorKind::ConstantNameConflict,
                    format!(
                        "Function parameter '{}' cannot shadow a constant in '{}'.",
                        parameter, function.name
                    ),
                    "Rename the parameter so it does not conflict with a constant.".to_string(),
                    function.location.clone(),
                    function.name_range.clone(),
                );
            }

            function_scope.variables.insert(parameter.clone());
        }

        analyzer.analyze_block(&function.body, &mut function_scope, true);

        function_index += 1;
    }

    if analyzer.errors.is_empty() {
        Ok(())
    } else {
        Err(analyzer.errors)
    }
}

pub fn analyze(statements: &[Statement]) -> Result<(), Vec<SemanticError>> {
    analyze_groups(&[], &[(statements.to_vec(), Vec::new(), None)])
}

pub fn analyze_with_source(
    statements: &[Statement],
    source: &str,
) -> Result<(), Vec<SemanticError>> {
    let source_lines = source.lines().map(str::to_string).collect();

    analyze_groups(&[], &[(statements.to_vec(), source_lines, None)])
}

pub fn analyze_with_source_groups(
    imports: &[Statement],
    groups: &[(Vec<Statement>, Vec<String>)],
) -> Result<(), Vec<SemanticError>> {
    let groups_with_files: Vec<_> = groups
        .iter()
        .map(|(statements, source_lines)| (statements.clone(), source_lines.clone(), None))
        .collect();

    analyze_groups(imports, &groups_with_files)
}

pub fn analyze_with_named_source_groups(
    imports: &[Statement],
    groups: &[SemanticSourceGroup],
) -> Result<(), Vec<SemanticError>> {
    let groups_with_files: Vec<_> = groups
        .iter()
        .map(|group| {
            (
                group.statements.clone(),
                group.source_lines.clone(),
                Some(group.path.display().to_string()),
            )
        })
        .collect();

    analyze_groups(imports, &groups_with_files)
}

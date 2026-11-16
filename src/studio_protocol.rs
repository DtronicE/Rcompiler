//! SEMA Studio protocol: a JSON-RPC 2.0 service that exposes compilation,
//! live debugging, visualization state and breakpoint management.

use crate::breakpoint::{
    Breakpoint, BreakpointGroupInfo, BreakpointHit, BreakpointHitKind, BreakpointId,
    BreakpointInfo, ValueComparison,
};
use crate::evaluator::Value;
use crate::event_category::ExecutionEventCategory;
use crate::parser::Statement;
use crate::snapshot::ExecutionScope;
use crate::{LiveDebuggerSession, compile_with_diagnostics};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};

// -----------------------------------------------------------------------------
// Constants
// -----------------------------------------------------------------------------

/// Current JSON-RPC protocol version.
pub const JSON_RPC_VERSION: &str = "2.0";

/// Version of the SEMA Studio communication protocol.
pub const STUDIO_PROTOCOL_VERSION: u32 = 1;

/// JSON-RPC server error: server not initialized (or already shut down).
const SERVER_NOT_INITIALIZED: i32 = -32002;

/// Server error: the requested operation is invalid in the current execution state.
const INVALID_EXECUTION_STATE: i32 = -32010;

// -----------------------------------------------------------------------------
// JSON-RPC envelope types
// -----------------------------------------------------------------------------

/// A JSON-RPC request received by the Studio service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<JsonValue>,
    pub method: String,
    #[serde(default)]
    pub params: Option<JsonValue>,
}

/// A successful JSON-RPC response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: JsonValue,
    pub result: JsonValue,
}

/// A failed JSON-RPC response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcErrorResponse {
    pub jsonrpc: String,
    pub id: JsonValue,
    pub error: JsonRpcError,
}

/// Either kind of JSON-RPC response.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum JsonRpcMessageResponse {
    Success(JsonRpcResponse),
    Error(JsonRpcErrorResponse),
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<JsonValue>,
}

impl JsonRpcError {
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: JsonValue) -> Self {
        self.data = Some(data);
        self
    }

    pub fn parse_error() -> Self {
        Self::new(-32700, "Parse error")
    }

    pub fn invalid_request() -> Self {
        Self::new(-32600, "Invalid request")
    }

    pub fn method_not_found(method: &str) -> Self {
        Self::new(-32601, format!("Method not found: {method}"))
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(-32602, message)
    }

    pub fn internal_error() -> Self {
        Self::new(-32603, "Internal error")
    }

    /// Error for requests that need a live session when none exists.
    pub fn no_active_session() -> Self {
        Self::new(INVALID_EXECUTION_STATE, "No execution session is active")
    }
}

/// Serializes a value into JSON, mapping failure to an internal error.
fn to_json<T: Serialize>(value: T) -> Result<JsonValue, JsonRpcError> {
    serde_json::to_value(value).map_err(|_| JsonRpcError::internal_error())
}

// -----------------------------------------------------------------------------
// Parameter helpers
// -----------------------------------------------------------------------------

type Params = JsonMap<String, JsonValue>;

/// Requires the request params to be a JSON object.
fn params_object<'a>(
    params: &'a Option<JsonValue>,
    method: &str,
) -> Result<&'a Params, JsonRpcError> {
    params
        .as_ref()
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            JsonRpcError::invalid_params(format!("{method} parameters must be an object"))
        })
}

fn require_str<'a>(object: &'a Params, key: &str, message: &str) -> Result<&'a str, JsonRpcError> {
    object
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| JsonRpcError::invalid_params(message))
}

fn require_breakpoint_id(object: &Params) -> Result<u64, JsonRpcError> {
    object
        .get("id")
        .and_then(JsonValue::as_u64)
        .ok_or_else(|| JsonRpcError::invalid_params("A numeric breakpoint 'id' is required"))
}

fn require_enabled(object: &Params) -> Result<bool, JsonRpcError> {
    object
        .get("enabled")
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| JsonRpcError::invalid_params("A boolean 'enabled' parameter is required"))
}

/// Reads an optional string `group` parameter.
fn optional_group(object: &Params) -> Result<Option<&str>, JsonRpcError> {
    object
        .get("group")
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| JsonRpcError::invalid_params("Breakpoint group must be a string"))
        })
        .transpose()
}

fn group_not_found(name: &str) -> JsonRpcError {
    JsonRpcError::invalid_params(format!("Breakpoint group '{name}' does not exist"))
}

// -----------------------------------------------------------------------------
// Diagnostics
// -----------------------------------------------------------------------------

/// Serializable diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioDiagnosticSeverity {
    Error,
}

/// A compiler diagnostic exposed through the Studio protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudioDiagnostic {
    pub code: String,
    pub category: String,
    pub severity: StudioDiagnosticSeverity,
    pub message: String,
    pub suggestion: String,
    pub file: Option<String>,
    pub location: Option<crate::diagnostics::SourceLocation>,
    pub range: Option<crate::diagnostics::SourceRange>,
    pub source_line: Option<String>,
}

impl From<&crate::diagnostics::Diagnostic> for StudioDiagnostic {
    fn from(diagnostic: &crate::diagnostics::Diagnostic) -> Self {
        Self {
            code: diagnostic.code.clone(),
            category: diagnostic.category.clone(),
            severity: StudioDiagnosticSeverity::Error,
            message: diagnostic.message.clone(),
            suggestion: diagnostic.suggestion.clone(),
            file: diagnostic.file.clone(),
            location: diagnostic.location.clone(),
            range: diagnostic.range.clone(),
            source_line: diagnostic.source_line.clone(),
        }
    }
}

/// Builds a diagnostic from a lexical error, optionally tagged with a file.
macro_rules! lexical_diagnostic {
    ($error:expr, $file:expr) => {{
        let error = $error;
        StudioDiagnostic {
            code: error.code.to_string(),
            category: error.category.to_string(),
            severity: StudioDiagnosticSeverity::Error,
            message: error.message.to_string(),
            suggestion: error.suggestion.to_string(),
            file: $file,
            location: Some((*error.location).clone()),
            range: Some((*error.range).clone()),
            source_line: Some(error.source_line.to_string()),
        }
    }};
}

/// Converts compiler errors into serializable Studio diagnostics.
pub fn diagnostics_from_compile_error(
    error: &crate::CompileDiagnosticError,
) -> Vec<StudioDiagnostic> {
    use crate::CompileDiagnosticError;

    match error {
        CompileDiagnosticError::Lexical(error) => {
            vec![lexical_diagnostic!(error, None)]
        }

        CompileDiagnosticError::Syntax(error) => {
            vec![StudioDiagnostic::from(&error.diagnostic())]
        }

        CompileDiagnosticError::LexicalFile { path, error } => {
            vec![lexical_diagnostic!(error, Some(path.display().to_string()))]
        }

        CompileDiagnosticError::SyntaxFile { path, error } => {
            let mut diagnostic = StudioDiagnostic::from(&error.diagnostic());
            diagnostic.file = Some(path.display().to_string());
            vec![diagnostic]
        }

        CompileDiagnosticError::Semantic(errors) => errors
            .iter()
            .map(|error| StudioDiagnostic::from(&error.diagnostic()))
            .collect(),

        CompileDiagnosticError::Module(message) => vec![StudioDiagnostic {
            code: "MOD001".to_string(),
            category: "MODULE".to_string(),
            severity: StudioDiagnosticSeverity::Error,
            message: message.clone(),
            suggestion: String::new(),
            file: None,
            location: None,
            range: None,
            source_line: None,
        }],
    }
}

// -----------------------------------------------------------------------------
// Breakpoint protocol DTOs
// -----------------------------------------------------------------------------

/// Event categories accepted by Studio breakpoint requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioEventCategory {
    Variable,
    Output,
    Condition,
    Loop,
    Function,
    World,
}

impl From<StudioEventCategory> for ExecutionEventCategory {
    fn from(category: StudioEventCategory) -> Self {
        match category {
            StudioEventCategory::Variable => Self::Variable,
            StudioEventCategory::Output => Self::Output,
            StudioEventCategory::Condition => Self::Condition,
            StudioEventCategory::Loop => Self::Loop,
            StudioEventCategory::Function => Self::Function,
            StudioEventCategory::World => Self::World,
        }
    }
}

impl From<ExecutionEventCategory> for StudioEventCategory {
    fn from(category: ExecutionEventCategory) -> Self {
        match category {
            ExecutionEventCategory::Variable => Self::Variable,
            ExecutionEventCategory::Output => Self::Output,
            ExecutionEventCategory::Condition => Self::Condition,
            ExecutionEventCategory::Loop => Self::Loop,
            ExecutionEventCategory::Function => Self::Function,
            ExecutionEventCategory::World => Self::World,
        }
    }
}

/// Value comparison accepted by variable-value breakpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioValueComparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl From<StudioValueComparison> for ValueComparison {
    fn from(comparison: StudioValueComparison) -> Self {
        match comparison {
            StudioValueComparison::Equal => Self::Equal,
            StudioValueComparison::NotEqual => Self::NotEqual,
            StudioValueComparison::Less => Self::Less,
            StudioValueComparison::LessEqual => Self::LessEqual,
            StudioValueComparison::Greater => Self::Greater,
            StudioValueComparison::GreaterEqual => Self::GreaterEqual,
        }
    }
}

impl From<ValueComparison> for StudioValueComparison {
    fn from(comparison: ValueComparison) -> Self {
        match comparison {
            ValueComparison::Equal => Self::Equal,
            ValueComparison::NotEqual => Self::NotEqual,
            ValueComparison::Less => Self::Less,
            ValueComparison::LessEqual => Self::LessEqual,
            ValueComparison::Greater => Self::Greater,
            ValueComparison::GreaterEqual => Self::GreaterEqual,
        }
    }
}

/// Serializable SEMA runtime value used in breakpoint requests and responses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum StudioRuntimeValue {
    Number(i64),
    String(String),
    Boolean(bool),
    Array(Vec<StudioRuntimeValue>),
}

impl From<StudioRuntimeValue> for Value {
    fn from(value: StudioRuntimeValue) -> Self {
        match value {
            StudioRuntimeValue::Number(value) => Self::Number(value),
            StudioRuntimeValue::String(value) => Self::String(value),
            StudioRuntimeValue::Boolean(value) => Self::Boolean(value),
            StudioRuntimeValue::Array(values) => {
                Self::Array(values.into_iter().map(Value::from).collect())
            }
        }
    }
}

impl From<&Value> for StudioRuntimeValue {
    fn from(value: &Value) -> Self {
        match value {
            Value::Number(value) => Self::Number(*value),
            Value::String(value) => Self::String(value.clone()),
            Value::Boolean(value) => Self::Boolean(*value),
            Value::Array(values) => {
                Self::Array(values.iter().map(StudioRuntimeValue::from).collect())
            }
        }
    }
}

/// A breakpoint rule received from or returned to Studio.
///
/// ```json
/// {"type":"source_line","line":3}
/// {"type":"source_location","line":3,"column":5}
/// {"type":"category","category":"output"}
/// {
///   "type":"variable_value",
///   "name":"score",
///   "comparison":"greater_equal",
///   "value":{"type":"number","value":10}
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StudioBreakpointRule {
    SourceLine {
        line: usize,
    },
    SourceLocation {
        line: usize,
        column: usize,
    },
    Category {
        category: StudioEventCategory,
    },
    VariableValue {
        name: String,
        comparison: StudioValueComparison,
        value: StudioRuntimeValue,
    },
}

impl From<StudioBreakpointRule> for Breakpoint {
    fn from(rule: StudioBreakpointRule) -> Self {
        match rule {
            StudioBreakpointRule::SourceLine { line } => Self::SourceLine { line },
            StudioBreakpointRule::SourceLocation { line, column } => {
                Self::SourceLocation { line, column }
            }
            StudioBreakpointRule::Category { category } => Self::Category {
                category: category.into(),
            },
            StudioBreakpointRule::VariableValue {
                name,
                comparison,
                value,
            } => Self::VariableValue {
                name,
                comparison: comparison.into(),
                value: value.into(),
            },
        }
    }
}

impl From<&Breakpoint> for StudioBreakpointRule {
    fn from(breakpoint: &Breakpoint) -> Self {
        match breakpoint {
            Breakpoint::SourceLine { line } => Self::SourceLine { line: *line },
            Breakpoint::SourceLocation { line, column } => Self::SourceLocation {
                line: *line,
                column: *column,
            },
            Breakpoint::Category { category } => Self::Category {
                category: (*category).into(),
            },
            Breakpoint::VariableValue {
                name,
                comparison,
                value,
            } => Self::VariableValue {
                name: name.clone(),
                comparison: (*comparison).into(),
                value: StudioRuntimeValue::from(value),
            },
        }
    }
}

/// Inspection DTO for one configured breakpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudioBreakpointDto {
    pub id: u64,
    pub group: String,
    pub enabled: bool,
    pub group_enabled: bool,
    pub rule: StudioBreakpointRule,
}

impl From<&BreakpointInfo> for StudioBreakpointDto {
    fn from(info: &BreakpointInfo) -> Self {
        Self {
            id: info.id.0,
            group: info.group.clone(),
            enabled: info.enabled,
            group_enabled: info.group_enabled,
            rule: StudioBreakpointRule::from(&info.breakpoint),
        }
    }
}

/// Inspection DTO for one breakpoint group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioBreakpointGroupDto {
    pub name: String,
    pub enabled: bool,
    pub breakpoint_count: usize,
}

impl From<BreakpointGroupInfo> for StudioBreakpointGroupDto {
    fn from(info: BreakpointGroupInfo) -> Self {
        Self {
            name: info.name,
            enabled: info.enabled,
            breakpoint_count: info.breakpoint_count,
        }
    }
}

/// Serializable execution scope for variable-value breakpoint hits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StudioExecutionScope {
    Global,
    Function { name: String },
}

impl From<&ExecutionScope> for StudioExecutionScope {
    fn from(scope: &ExecutionScope) -> Self {
        match scope {
            ExecutionScope::Global => Self::Global,
            ExecutionScope::Function { name } => Self::Function { name: name.clone() },
        }
    }
}

/// Describes the runtime event or snapshot that caused a breakpoint hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StudioBreakpointHitKind {
    Event {
        category: StudioEventCategory,
        location: Option<JsonValue>,
    },
    VariableValue {
        name: String,
        comparison: StudioValueComparison,
        actual: StudioRuntimeValue,
        expected: StudioRuntimeValue,
        scope: StudioExecutionScope,
        location: Option<JsonValue>,
    },
}

/// Inspection DTO for a breakpoint hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudioBreakpointHitDto {
    pub breakpoint_index: usize,
    pub breakpoint_id: u64,
    pub group: String,
    pub position: usize,
    pub rule: StudioBreakpointRule,
    pub details: StudioBreakpointHitKind,
}

fn source_location_to_json(location: &Option<crate::lexer::SourceLocation>) -> Option<JsonValue> {
    location
        .as_ref()
        .and_then(|location| serde_json::to_value(location).ok())
}

impl From<&BreakpointHit> for StudioBreakpointHitDto {
    fn from(hit: &BreakpointHit) -> Self {
        let details = match &hit.kind {
            BreakpointHitKind::Event { category, location } => StudioBreakpointHitKind::Event {
                category: (*category).into(),
                location: source_location_to_json(location),
            },
            BreakpointHitKind::VariableValue {
                name,
                comparison,
                actual,
                expected,
                scope,
                location,
            } => StudioBreakpointHitKind::VariableValue {
                name: name.clone(),
                comparison: (*comparison).into(),
                actual: StudioRuntimeValue::from(actual),
                expected: StudioRuntimeValue::from(expected),
                scope: StudioExecutionScope::from(scope),
                location: source_location_to_json(location),
            },
        };

        Self {
            breakpoint_index: hit.breakpoint_index,
            breakpoint_id: hit.breakpoint_id.0,
            group: hit.group.clone(),
            position: hit.position,
            rule: StudioBreakpointRule::from(&hit.breakpoint),
            details,
        }
    }
}

fn hit_dtos(session: &LiveDebuggerSession) -> Vec<StudioBreakpointHitDto> {
    session
        .current_hits()
        .iter()
        .map(StudioBreakpointHitDto::from)
        .collect()
}

// -----------------------------------------------------------------------------
// Protocol initialization
// -----------------------------------------------------------------------------

/// Returns the initial protocol capabilities.
pub fn initialize_result() -> JsonValue {
    serde_json::json!({
        "protocol_version": STUDIO_PROTOCOL_VERSION,
        "jsonrpc_version": JSON_RPC_VERSION,
        "visualization_schema_version":
            crate::visualization::VISUALIZATION_SCHEMA_VERSION,
        "capabilities": {
            "compile": true,
            "execution": true,
            "step": true,
            "continue": true,
            "stop": true,
            "visualization": true,
            "breakpoints": true,
            "multiple_sessions": false
        }
    })
}

// -----------------------------------------------------------------------------
// Persistent service
// -----------------------------------------------------------------------------

/// Persistent state for one SEMA Studio service process.
///
/// One service owns one compiled program and at most one active
/// live debugger session.
#[derive(Debug, Default)]
pub struct StudioProtocolService {
    initialized: bool,
    shutdown: bool,
    compiled_program: Option<Vec<Statement>>,
    session: Option<LiveDebuggerSession>,
}

impl StudioProtocolService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown
    }

    /// Processes one JSON-RPC input line.
    ///
    /// Notifications (requests without an `id`) are processed but never
    /// produce a response, even when they fail. Malformed input produces a
    /// JSON-RPC error response.
    pub fn handle_json_line(&mut self, input: &str) -> Option<String> {
        let request = match Self::parse_request(input) {
            Ok(request) => request,
            Err((id, error)) => return Self::serialize_error(id, error),
        };

        let id = request.id.clone();
        let outcome = self.dispatch(request);

        // No id means notification: process, but do not respond.
        let id = id?;

        match outcome {
            Ok(result) => Self::serialize_success(id, result),
            Err(error) => Self::serialize_error(id, error),
        }
    }

    /// Validates the JSON-RPC envelope.
    ///
    /// On failure returns the id to echo (null if it cannot be determined)
    /// together with the error to report.
    fn parse_request(input: &str) -> Result<JsonRpcRequest, (JsonValue, JsonRpcError)> {
        let value = serde_json::from_str::<JsonValue>(input)
            .map_err(|_| (JsonValue::Null, JsonRpcError::parse_error()))?;

        let object = value
            .as_object()
            .ok_or((JsonValue::Null, JsonRpcError::invalid_request()))?;

        // Ids must be strings or numbers; anything else cannot be echoed back.
        let id_is_valid = |id: &JsonValue| id.is_string() || id.is_number();

        let echo_id = match object.get("id") {
            Some(id) if id_is_valid(id) => id.clone(),
            _ => JsonValue::Null,
        };
        let invalid = || (echo_id.clone(), JsonRpcError::invalid_request());

        if object.get("id").is_some_and(|id| !id_is_valid(id)) {
            return Err(invalid());
        }

        if object.get("jsonrpc").and_then(JsonValue::as_str) != Some(JSON_RPC_VERSION) {
            return Err(invalid());
        }

        match object.get("method").and_then(JsonValue::as_str) {
            Some(method) if !method.is_empty() => {}
            _ => return Err(invalid()),
        }

        if object
            .get("params")
            .is_some_and(|params| !params.is_object() && !params.is_array())
        {
            return Err(invalid());
        }

        serde_json::from_value::<JsonRpcRequest>(value).map_err(|_| invalid())
    }

    fn dispatch(&mut self, request: JsonRpcRequest) -> Result<JsonValue, JsonRpcError> {
        let method = request.method.as_str();

        // After shutdown only `exit` is accepted.
        if self.shutdown && method != "exit" {
            return Err(JsonRpcError::new(
                SERVER_NOT_INITIALIZED,
                "The Studio service has shut down",
            ));
        }

        match method {
            "initialize" => {
                self.initialized = true;
                return Ok(initialize_result());
            }
            "exit" => {
                self.shutdown = true;
                self.session = None;
                self.compiled_program = None;
                return Ok(JsonValue::Null);
            }
            _ => {}
        }

        if !self.initialized {
            return Err(JsonRpcError::new(
                SERVER_NOT_INITIALIZED,
                "The Studio service must be initialized first",
            ));
        }

        match method {
            "compile" => self.compile(request.params),
            "start" => self.start(),
            "step" => self.step(),
            "continue" => self.continue_execution(),
            "stop" => self.stop(),
            "get_state" => self.get_state(),
            "add_breakpoint" => self.add_breakpoint(request.params),
            "list_breakpoints" => self.list_breakpoints(request.params),
            "remove_breakpoint" => self.remove_breakpoint(request.params),
            "set_breakpoint_enabled" => self.set_breakpoint_enabled(request.params),
            "create_breakpoint_group" => self.create_breakpoint_group(request.params),
            "list_breakpoint_groups" => self.list_breakpoint_groups(),
            "set_breakpoint_group_enabled" => self.set_breakpoint_group_enabled(request.params),
            "get_breakpoint_hits" => self.get_breakpoint_hits(),
            "shutdown" => {
                self.shutdown = true;
                Ok(JsonValue::Null)
            }
            _ => Err(JsonRpcError::method_not_found(method)),
        }
    }

    // -- Session access -------------------------------------------------------

    fn active_session(&self) -> Result<&LiveDebuggerSession, JsonRpcError> {
        self.session
            .as_ref()
            .ok_or_else(JsonRpcError::no_active_session)
    }

    fn active_session_mut(&mut self) -> Result<&mut LiveDebuggerSession, JsonRpcError> {
        self.session
            .as_mut()
            .ok_or_else(JsonRpcError::no_active_session)
    }

    // -- Compilation and execution -------------------------------------------

    fn compile(&mut self, params: Option<JsonValue>) -> Result<JsonValue, JsonRpcError> {
        let params = params.unwrap_or_else(|| serde_json::json!({}));

        let object = params
            .as_object()
            .ok_or_else(|| JsonRpcError::invalid_params("Compile parameters must be an object"))?;

        let source = require_str(
            object,
            "source",
            "Compile requires a string parameter named 'source'",
        )?;

        // Any previous program and session are invalidated by a new compile.
        self.session = None;
        self.compiled_program = None;

        match compile_with_diagnostics(source) {
            Ok(statements) => {
                let statement_count = statements.len();
                self.compiled_program = Some(statements);

                Ok(serde_json::json!({
                    "compiled": true,
                    "statement_count": statement_count,
                    "diagnostics": []
                }))
            }
            Err(error) => Ok(serde_json::json!({
                "compiled": false,
                "statement_count": 0,
                "diagnostics": diagnostics_from_compile_error(&error)
            })),
        }
    }

    fn start(&mut self) -> Result<JsonValue, JsonRpcError> {
        let statements = self.compiled_program.as_ref().ok_or_else(|| {
            JsonRpcError::new(
                INVALID_EXECUTION_STATE,
                "Compile a program successfully before starting execution",
            )
        })?;

        self.session = Some(LiveDebuggerSession::new(statements));

        self.get_state()
    }

    fn step(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.active_session_mut()?.step();
        self.get_state()
    }

    fn continue_execution(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.active_session_mut()?.continue_execution();
        self.get_state()
    }

    fn stop(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.active_session_mut()?.stop();
        self.get_state()
    }

    /// Returns the visualization state extended with breakpoint hit information.
    fn get_state(&self) -> Result<JsonValue, JsonRpcError> {
        let session = self.active_session()?;

        let state = crate::visualization::RuntimeVisualizationState::from_live_debugger(session);
        let mut value = to_json(state)?;

        let object = value
            .as_object_mut()
            .ok_or_else(JsonRpcError::internal_error)?;

        object.insert("breakpoint_hits".to_string(), to_json(hit_dtos(session))?);
        object.insert(
            "last_breakpoint_position".to_string(),
            to_json(session.last_hit_position())?,
        );

        Ok(value)
    }

    // -- Breakpoints ----------------------------------------------------------

    fn add_breakpoint(&mut self, params: Option<JsonValue>) -> Result<JsonValue, JsonRpcError> {
        let object = params_object(&params, "add_breakpoint")?;

        let rule_value = object.get("breakpoint").cloned().ok_or_else(|| {
            JsonRpcError::invalid_params("add_breakpoint requires a 'breakpoint' object")
        })?;

        let rule: StudioBreakpointRule = serde_json::from_value(rule_value).map_err(|error| {
            JsonRpcError::invalid_params(format!("Invalid breakpoint rule: {error}"))
        })?;

        let breakpoint = Breakpoint::from(rule);
        let group = optional_group(object)?;

        let session = self.active_session_mut()?;

        let id = match group {
            Some(group) => {
                if !session.breakpoints().has_group(group) {
                    return Err(group_not_found(group));
                }

                session
                    .add_breakpoint_to_group(group, breakpoint)
                    .ok_or_else(|| {
                        JsonRpcError::invalid_params(
                            "An identical breakpoint is already registered in another group",
                        )
                    })?
            }
            None => session.add_breakpoint(breakpoint),
        };

        let info = session
            .breakpoints()
            .get(id)
            .ok_or_else(JsonRpcError::internal_error)?;

        to_json(StudioBreakpointDto::from(&info))
    }

    fn list_breakpoints(&self, params: Option<JsonValue>) -> Result<JsonValue, JsonRpcError> {
        let session = self.active_session()?;

        let group = match &params {
            Some(_) => optional_group(params_object(&params, "list_breakpoints")?)?,
            None => None,
        };

        let entries = match group {
            Some(group) => {
                if !session.breakpoints().has_group(group) {
                    return Err(group_not_found(group));
                }
                session.breakpoints().entries_in_group(group)
            }
            None => session.breakpoints().entries(),
        };

        let dtos: Vec<StudioBreakpointDto> =
            entries.iter().map(StudioBreakpointDto::from).collect();

        to_json(dtos)
    }

    fn remove_breakpoint(&mut self, params: Option<JsonValue>) -> Result<JsonValue, JsonRpcError> {
        let object = params_object(&params, "remove_breakpoint")?;
        let id = require_breakpoint_id(object)?;

        let removed = self
            .active_session_mut()?
            .breakpoints_mut()
            .remove_by_id(BreakpointId(id));

        Ok(serde_json::json!({ "removed": removed, "id": id }))
    }

    fn set_breakpoint_enabled(
        &mut self,
        params: Option<JsonValue>,
    ) -> Result<JsonValue, JsonRpcError> {
        let object = params_object(&params, "set_breakpoint_enabled")?;
        let id = require_breakpoint_id(object)?;
        let enabled = require_enabled(object)?;

        let session = self.active_session_mut()?;

        if !session
            .breakpoints_mut()
            .set_enabled(BreakpointId(id), enabled)
        {
            return Err(JsonRpcError::invalid_params(format!(
                "Breakpoint with ID {id} does not exist"
            )));
        }

        let info = session
            .breakpoints()
            .get(BreakpointId(id))
            .ok_or_else(JsonRpcError::internal_error)?;

        to_json(StudioBreakpointDto::from(&info))
    }

    fn create_breakpoint_group(
        &mut self,
        params: Option<JsonValue>,
    ) -> Result<JsonValue, JsonRpcError> {
        let object = params_object(&params, "create_breakpoint_group")?;
        let name = require_str(object, "name", "A string 'name' is required for the group")?;

        let created = self
            .active_session_mut()?
            .breakpoints_mut()
            .create_group(name);

        Ok(serde_json::json!({
            "created": created,
            "name": name.trim()
        }))
    }

    fn list_breakpoint_groups(&self) -> Result<JsonValue, JsonRpcError> {
        let groups: Vec<StudioBreakpointGroupDto> = self
            .active_session()?
            .breakpoints()
            .groups()
            .into_iter()
            .map(StudioBreakpointGroupDto::from)
            .collect();

        to_json(groups)
    }

    fn set_breakpoint_group_enabled(
        &mut self,
        params: Option<JsonValue>,
    ) -> Result<JsonValue, JsonRpcError> {
        let object = params_object(&params, "set_breakpoint_group_enabled")?;
        let name = require_str(object, "name", "A string group 'name' is required")?;
        let enabled = require_enabled(object)?;

        let session = self.active_session_mut()?;

        if !session.breakpoints_mut().set_group_enabled(name, enabled) {
            return Err(group_not_found(name));
        }

        let group = session
            .breakpoints()
            .groups()
            .into_iter()
            .find(|group| group.name == name.trim())
            .ok_or_else(JsonRpcError::internal_error)?;

        to_json(StudioBreakpointGroupDto::from(group))
    }

    fn get_breakpoint_hits(&self) -> Result<JsonValue, JsonRpcError> {
        let session = self.active_session()?;

        Ok(serde_json::json!({
            "position": session.last_hit_position(),
            "hits": hit_dtos(session)
        }))
    }

    // -- Serialization --------------------------------------------------------

    fn serialize_success(id: JsonValue, result: JsonValue) -> Option<String> {
        serde_json::to_string(&JsonRpcMessageResponse::Success(JsonRpcResponse {
            jsonrpc: JSON_RPC_VERSION.to_string(),
            id,
            result,
        }))
        .ok()
    }

    fn serialize_error(id: JsonValue, error: JsonRpcError) -> Option<String> {
        serde_json::to_string(&JsonRpcMessageResponse::Error(JsonRpcErrorResponse {
            jsonrpc: JSON_RPC_VERSION.to_string(),
            id,
            error,
        }))
        .ok()
    }
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breakpoint::DEFAULT_BREAKPOINT_GROUP;
    use crate::diagnostics::{Diagnostic, DiagnosticSeverity, SourceLocation};

    // -- Helpers --------------------------------------------------------------

    fn send(service: &mut StudioProtocolService, request: JsonValue) -> JsonValue {
        let input = serde_json::to_string(&request).expect("request should serialize");

        let output = service
            .handle_json_line(&input)
            .expect("request should produce a response");

        serde_json::from_str(&output).expect("response should be valid JSON")
    }

    fn request(id: u64, method: &str, params: JsonValue) -> JsonValue {
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        })
    }

    fn initialize(service: &mut StudioProtocolService) {
        let response = send(service, request(1, "initialize", serde_json::json!({})));

        assert!(response.get("result").is_some());
    }

    fn prepare_session(service: &mut StudioProtocolService, source: &str) {
        initialize(service);

        let compile = send(
            service,
            request(2, "compile", serde_json::json!({ "source": source })),
        );
        assert_eq!(compile["result"]["compiled"], true);

        let start = send(service, request(3, "start", serde_json::json!({})));
        assert_eq!(start["result"]["status"], "ready");
    }

    fn add_source_line(service: &mut StudioProtocolService, id: u64, line: u64) -> JsonValue {
        send(
            service,
            request(
                id,
                "add_breakpoint",
                serde_json::json!({ "breakpoint": { "type": "source_line", "line": line } }),
            ),
        )
    }

    fn create_group(service: &mut StudioProtocolService, id: u64, name: &str) -> JsonValue {
        send(
            service,
            request(
                id,
                "create_breakpoint_group",
                serde_json::json!({ "name": name }),
            ),
        )
    }

    // -- Envelope types -------------------------------------------------------

    #[test]
    fn json_rpc_request_deserializes() {
        let request = serde_json::from_str::<JsonRpcRequest>(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .expect("request should deserialize");

        assert_eq!(request.jsonrpc, "2.0");
        assert_eq!(request.id, Some(JsonValue::from(1)));
        assert_eq!(request.method, "initialize");
    }

    #[test]
    fn json_rpc_request_supports_notifications_without_id() {
        let request =
            serde_json::from_str::<JsonRpcRequest>(r#"{"jsonrpc":"2.0","method":"shutdown"}"#)
                .expect("notification should deserialize");

        assert_eq!(request.id, None);
    }

    #[test]
    fn json_rpc_response_serializes_with_standard_fields() {
        let response = JsonRpcResponse {
            jsonrpc: JSON_RPC_VERSION.to_string(),
            id: JsonValue::from(1),
            result: serde_json::json!({ "ready": true }),
        };

        let value = serde_json::to_value(response).expect("response should serialize");

        assert_eq!(value["jsonrpc"], "2.0");
        assert_eq!(value["id"], 1);
        assert_eq!(value["result"]["ready"], true);
    }

    #[test]
    fn json_rpc_error_omits_missing_data() {
        let value = serde_json::to_value(JsonRpcError::method_not_found("unknown"))
            .expect("error should serialize");

        assert_eq!(value["code"], -32601);
        assert_eq!(value["message"], "Method not found: unknown");
        assert!(value.get("data").is_none());
    }

    #[test]
    fn json_rpc_error_includes_data_when_present() {
        let error = JsonRpcError::internal_error().with_data(serde_json::json!({ "detail": 1 }));

        let value = serde_json::to_value(error).expect("error should serialize");

        assert_eq!(value["code"], -32603);
        assert_eq!(value["data"]["detail"], 1);
    }

    // -- Diagnostics ----------------------------------------------------------

    #[test]
    fn diagnostic_conversion_preserves_source_information() {
        let diagnostic = Diagnostic::new(
            "SEM001",
            "VARIABLE",
            DiagnosticSeverity::Error,
            "Undefined variable",
            "Declare the variable first",
            Some(SourceLocation { line: 3, column: 5 }),
        )
        .with_source_line("show(score)");

        let converted = StudioDiagnostic::from(&diagnostic);

        assert_eq!(converted.code, "SEM001");
        assert_eq!(converted.category, "VARIABLE");
        assert_eq!(converted.message, "Undefined variable");
        assert_eq!(converted.suggestion, "Declare the variable first");
        assert_eq!(
            converted.location,
            Some(SourceLocation { line: 3, column: 5 })
        );
        assert_eq!(converted.source_line.as_deref(), Some("show(score)"));
    }

    #[test]
    fn studio_diagnostic_round_trips_through_json() {
        let diagnostic = StudioDiagnostic {
            code: "SEM001".to_string(),
            category: "VARIABLE".to_string(),
            severity: StudioDiagnosticSeverity::Error,
            message: "Undefined variable".to_string(),
            suggestion: "Declare it first".to_string(),
            file: None,
            location: Some(SourceLocation { line: 1, column: 4 }),
            range: None,
            source_line: Some("show(x)".to_string()),
        };

        let json = serde_json::to_string(&diagnostic).expect("diagnostic should serialize");
        let restored: StudioDiagnostic =
            serde_json::from_str(&json).expect("diagnostic should deserialize");

        assert_eq!(restored, diagnostic);
    }

    // -- DTO conversions ------------------------------------------------------

    #[test]
    fn runtime_values_round_trip_through_studio_values() {
        let value = Value::Array(vec![
            Value::Number(3),
            Value::String("hi".to_string()),
            Value::Boolean(true),
        ]);

        let studio = StudioRuntimeValue::from(&value);
        let restored = Value::from(studio);

        assert_eq!(restored, value);
    }

    #[test]
    fn breakpoint_rules_round_trip_through_studio_rules() {
        let rule = StudioBreakpointRule::VariableValue {
            name: "score".to_string(),
            comparison: StudioValueComparison::GreaterEqual,
            value: StudioRuntimeValue::Number(10),
        };

        let breakpoint = Breakpoint::from(rule.clone());

        assert_eq!(StudioBreakpointRule::from(&breakpoint), rule);
    }

    #[test]
    fn breakpoint_rules_serialize_with_documented_shape() {
        let value =
            serde_json::to_value(StudioBreakpointRule::SourceLocation { line: 3, column: 5 })
                .expect("rule should serialize");

        assert_eq!(
            value,
            serde_json::json!({ "type": "source_location", "line": 3, "column": 5 })
        );
    }

    // -- Initialization -------------------------------------------------------

    #[test]
    fn initialize_result_reports_supported_capabilities() {
        let result = initialize_result();

        assert_eq!(result["protocol_version"], 1);
        assert_eq!(result["jsonrpc_version"], "2.0");
        assert_eq!(result["capabilities"]["compile"], true);
        assert_eq!(result["capabilities"]["visualization"], true);
        assert_eq!(result["capabilities"]["breakpoints"], true);
        assert_eq!(result["capabilities"]["multiple_sessions"], false);
    }

    #[test]
    fn service_requires_initialization() {
        let mut service = StudioProtocolService::new();

        let response = send(
            &mut service,
            request(1, "compile", serde_json::json!({ "source": "show(1)" })),
        );

        assert_eq!(response["error"]["code"], SERVER_NOT_INITIALIZED);
    }

    #[test]
    fn service_initializes_successfully() {
        let mut service = StudioProtocolService::new();

        initialize(&mut service);

        assert!(service.is_initialized());
        assert!(!service.is_shutdown());
    }

    // -- Envelope validation --------------------------------------------------

    #[test]
    fn service_rejects_malformed_json() {
        let mut service = StudioProtocolService::new();

        let response = service
            .handle_json_line("{invalid json")
            .expect("parse error should produce a response");

        let value: JsonValue = serde_json::from_str(&response).unwrap();

        assert_eq!(value["error"]["code"], -32700);
        assert_eq!(value["id"], JsonValue::Null);
    }

    #[test]
    fn service_rejects_non_object_requests() {
        let mut service = StudioProtocolService::new();

        let response = send_raw(&mut service, "[1, 2, 3]");

        assert_eq!(response["error"]["code"], -32600);
    }

    #[test]
    fn service_rejects_wrong_jsonrpc_version_and_echoes_id() {
        let mut service = StudioProtocolService::new();

        let response = send_raw(
            &mut service,
            r#"{"jsonrpc":"1.0","id":7,"method":"initialize"}"#,
        );

        assert_eq!(response["error"]["code"], -32600);
        assert_eq!(response["id"], 7);
    }

    #[test]
    fn service_rejects_missing_or_empty_method() {
        let mut service = StudioProtocolService::new();

        let missing = send_raw(&mut service, r#"{"jsonrpc":"2.0","id":1}"#);
        let empty = send_raw(&mut service, r#"{"jsonrpc":"2.0","id":2,"method":""}"#);

        assert_eq!(missing["error"]["code"], -32600);
        assert_eq!(empty["error"]["code"], -32600);
    }

    #[test]
    fn service_rejects_invalid_id_types() {
        let mut service = StudioProtocolService::new();

        let response = send_raw(
            &mut service,
            r#"{"jsonrpc":"2.0","id":{"nested":true},"method":"initialize"}"#,
        );

        assert_eq!(response["error"]["code"], -32600);
        assert_eq!(response["id"], JsonValue::Null);
    }

    #[test]
    fn service_rejects_scalar_params() {
        let mut service = StudioProtocolService::new();

        let response = send_raw(
            &mut service,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":5}"#,
        );

        assert_eq!(response["error"]["code"], -32600);
    }

    #[test]
    fn service_rejects_unknown_methods() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = send(
            &mut service,
            request(2, "unknown_method", serde_json::json!({})),
        );

        assert_eq!(response["error"]["code"], -32601);
    }

    #[test]
    fn service_handles_notifications_without_responses() {
        let mut service = StudioProtocolService::new();

        let response =
            service.handle_json_line(r#"{"jsonrpc":"2.0","method":"initialize","params":{}}"#);

        assert!(response.is_none());
        assert!(service.is_initialized());
    }

    #[test]
    fn service_swallows_errors_for_failing_notifications() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = service.handle_json_line(r#"{"jsonrpc":"2.0","method":"nope"}"#);

        assert!(response.is_none());
    }

    #[test]
    fn service_handles_shutdown_notification() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = service.handle_json_line(r#"{"jsonrpc":"2.0","method":"shutdown"}"#);

        assert!(response.is_none());
        assert!(service.is_shutdown());
    }

    #[test]
    fn service_rejects_requests_after_shutdown_except_exit() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        send(&mut service, request(2, "shutdown", serde_json::json!({})));

        let rejected = send(&mut service, request(3, "get_state", serde_json::json!({})));
        assert_eq!(rejected["error"]["code"], SERVER_NOT_INITIALIZED);

        let exited = send(&mut service, request(4, "exit", serde_json::json!({})));
        assert_eq!(exited["result"], JsonValue::Null);
    }

    #[test]
    fn exit_clears_program_and_session() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        send(&mut service, request(4, "exit", serde_json::json!({})));

        assert!(service.is_shutdown());
        assert!(service.session.is_none());
        assert!(service.compiled_program.is_none());
    }

    fn send_raw(service: &mut StudioProtocolService, input: &str) -> JsonValue {
        let output = service
            .handle_json_line(input)
            .expect("input should produce a response");

        serde_json::from_str(&output).expect("response should be valid JSON")
    }

    // -- Compilation and execution -------------------------------------------

    #[test]
    fn service_compiles_valid_source() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = send(
            &mut service,
            request(2, "compile", serde_json::json!({ "source": "show(1)" })),
        );

        assert_eq!(response["result"]["compiled"], true);
        assert_eq!(response["result"]["statement_count"], 1);
        assert_eq!(response["result"]["diagnostics"], serde_json::json!([]));
    }

    #[test]
    fn service_returns_structured_compiler_diagnostics() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = send(
            &mut service,
            request(2, "compile", serde_json::json!({ "source": "show(" })),
        );

        assert_eq!(response["result"]["compiled"], false);
        assert!(
            !response["result"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn service_requires_source_parameter_for_compile() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = send(&mut service, request(2, "compile", serde_json::json!({})));

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn failed_compile_discards_previous_program() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        send(
            &mut service,
            request(4, "compile", serde_json::json!({ "source": "show(" })),
        );

        let response = send(&mut service, request(5, "start", serde_json::json!({})));

        assert_eq!(response["error"]["code"], INVALID_EXECUTION_STATE);
        assert!(service.session.is_none());
    }

    #[test]
    fn service_starts_and_returns_visualization_state() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        send(
            &mut service,
            request(2, "compile", serde_json::json!({ "source": "show(1)" })),
        );

        let response = send(&mut service, request(3, "start", serde_json::json!({})));

        assert_eq!(response["result"]["schema_version"], 1);
        assert_eq!(response["result"]["status"], "ready");
        assert_eq!(response["result"]["steps_executed"], 0);
        assert_eq!(response["result"]["breakpoint_hits"], serde_json::json!([]));
    }

    #[test]
    fn service_steps_execution_and_returns_updated_state() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(&mut service, request(4, "step", serde_json::json!({})));

        assert_eq!(response["result"]["steps_executed"], 1);
        assert_eq!(response["result"]["status"], "completed");
    }

    #[test]
    fn service_continues_execution_to_completion() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(&mut service, request(4, "continue", serde_json::json!({})));

        assert_eq!(response["result"]["status"], "completed");
    }

    #[test]
    fn service_stops_execution_and_reports_state() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(&mut service, request(4, "stop", serde_json::json!({})));

        assert!(response.get("result").is_some());
        assert_eq!(response["result"]["schema_version"], 1);
    }

    #[test]
    fn service_get_state_matches_start_state() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(&mut service, request(4, "get_state", serde_json::json!({})));

        assert_eq!(response["result"]["status"], "ready");
        assert_eq!(response["result"]["breakpoint_hits"], serde_json::json!([]));
    }

    #[test]
    fn service_rejects_start_without_successful_compilation() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        let response = send(&mut service, request(2, "start", serde_json::json!({})));

        assert_eq!(response["error"]["code"], INVALID_EXECUTION_STATE);
    }

    #[test]
    fn service_rejects_execution_commands_without_session() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        for (id, method) in ["step", "continue", "stop", "get_state"].iter().enumerate() {
            let response = send(
                &mut service,
                request(id as u64 + 2, method, serde_json::json!({})),
            );

            assert_eq!(
                response["error"]["code"], INVALID_EXECUTION_STATE,
                "{method} should require an active session"
            );
        }
    }

    #[test]
    fn service_rejects_breakpoint_commands_without_session() {
        let mut service = StudioProtocolService::new();
        initialize(&mut service);

        for (id, method) in [
            "list_breakpoints",
            "list_breakpoint_groups",
            "get_breakpoint_hits",
        ]
        .iter()
        .enumerate()
        {
            let response = send(
                &mut service,
                request(id as u64 + 2, method, serde_json::json!({})),
            );

            assert_eq!(
                response["error"]["code"], INVALID_EXECUTION_STATE,
                "{method} should require an active session"
            );
        }
    }

    // -- Breakpoints ----------------------------------------------------------

    #[test]
    fn service_adds_and_lists_source_line_breakpoints() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = add_source_line(&mut service, 4, 1);

        assert_eq!(response["result"]["id"], 1);
        assert_eq!(response["result"]["rule"]["type"], "source_line");
        assert_eq!(response["result"]["rule"]["line"], 1);
        assert_eq!(response["result"]["group"], DEFAULT_BREAKPOINT_GROUP);

        let listed = send(
            &mut service,
            request(5, "list_breakpoints", serde_json::json!({})),
        );

        assert_eq!(listed["result"].as_array().unwrap().len(), 1);
        assert_eq!(listed["result"][0]["id"], 1);
    }

    #[test]
    fn service_lists_breakpoints_without_params() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        add_source_line(&mut service, 4, 1);

        let listed = send_raw(
            &mut service,
            r#"{"jsonrpc":"2.0","id":5,"method":"list_breakpoints"}"#,
        );

        assert_eq!(listed["result"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn service_adds_category_breakpoints() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({
                    "breakpoint": { "type": "category", "category": "output" }
                }),
            ),
        );

        assert_eq!(response["result"]["rule"]["category"], "output");
    }

    #[test]
    fn service_adds_variable_value_breakpoints() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({
                    "breakpoint": {
                        "type": "variable_value",
                        "name": "score",
                        "comparison": "greater_equal",
                        "value": { "type": "number", "value": 10 }
                    }
                }),
            ),
        );

        assert_eq!(response["result"]["rule"]["type"], "variable_value");
        assert_eq!(response["result"]["rule"]["name"], "score");
        assert_eq!(response["result"]["rule"]["comparison"], "greater_equal");
        assert_eq!(response["result"]["rule"]["value"]["type"], "number");
        assert_eq!(response["result"]["rule"]["value"]["value"], 10);
    }

    #[test]
    fn service_rejects_invalid_breakpoint_rules() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let unknown_type = send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({ "breakpoint": { "type": "teleport" } }),
            ),
        );
        let missing_rule = send(
            &mut service,
            request(5, "add_breakpoint", serde_json::json!({})),
        );

        assert_eq!(unknown_type["error"]["code"], -32602);
        assert_eq!(missing_rule["error"]["code"], -32602);
    }

    #[test]
    fn service_removes_breakpoints_by_stable_id() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        add_source_line(&mut service, 4, 1);

        let removed = send(
            &mut service,
            request(5, "remove_breakpoint", serde_json::json!({ "id": 1 })),
        );

        assert_eq!(removed["result"]["removed"], true);

        let listed = send(
            &mut service,
            request(6, "list_breakpoints", serde_json::json!({})),
        );

        assert_eq!(listed["result"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn service_reports_when_removing_unknown_breakpoint() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(4, "remove_breakpoint", serde_json::json!({ "id": 99 })),
        );

        assert_eq!(response["result"]["removed"], false);
        assert_eq!(response["result"]["id"], 99);
    }

    #[test]
    fn service_requires_numeric_id_to_remove_breakpoint() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(4, "remove_breakpoint", serde_json::json!({ "id": "one" })),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_changes_individual_breakpoint_enabled_state() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        add_source_line(&mut service, 4, 1);

        let response = send(
            &mut service,
            request(
                5,
                "set_breakpoint_enabled",
                serde_json::json!({ "id": 1, "enabled": false }),
            ),
        );

        assert_eq!(response["result"]["id"], 1);
        assert_eq!(response["result"]["enabled"], false);
    }

    #[test]
    fn service_rejects_enabling_unknown_breakpoint() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "set_breakpoint_enabled",
                serde_json::json!({ "id": 42, "enabled": true }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_requires_boolean_enabled_flag() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        add_source_line(&mut service, 4, 1);

        let response = send(
            &mut service,
            request(
                5,
                "set_breakpoint_enabled",
                serde_json::json!({ "id": 1, "enabled": "yes" }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    // -- Breakpoint groups ----------------------------------------------------

    #[test]
    fn service_creates_and_lists_breakpoint_groups() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let created = create_group(&mut service, 4, "Loops");

        assert_eq!(created["result"]["created"], true);
        assert_eq!(created["result"]["name"], "Loops");

        let listed = send(
            &mut service,
            request(5, "list_breakpoint_groups", serde_json::json!({})),
        );

        assert_eq!(listed["result"].as_array().unwrap().len(), 2);
        assert_eq!(listed["result"][0]["name"], DEFAULT_BREAKPOINT_GROUP);
        assert_eq!(listed["result"][1]["name"], "Loops");
        assert_eq!(listed["result"][1]["enabled"], true);
    }

    #[test]
    fn service_requires_name_to_create_group() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(4, "create_breakpoint_group", serde_json::json!({})),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_adds_breakpoints_to_named_groups() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        create_group(&mut service, 4, "Outputs");

        let added = send(
            &mut service,
            request(
                5,
                "add_breakpoint",
                serde_json::json!({
                    "group": "Outputs",
                    "breakpoint": { "type": "category", "category": "output" }
                }),
            ),
        );

        assert_eq!(added["result"]["group"], "Outputs");

        let listed = send(
            &mut service,
            request(
                6,
                "list_breakpoints",
                serde_json::json!({ "group": "Outputs" }),
            ),
        );

        assert_eq!(listed["result"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn service_rejects_adding_to_unknown_group() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({
                    "group": "Missing",
                    "breakpoint": { "type": "source_line", "line": 1 }
                }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_rejects_non_string_group_names() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({
                    "group": 5,
                    "breakpoint": { "type": "source_line", "line": 1 }
                }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_rejects_listing_unknown_group() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "list_breakpoints",
                serde_json::json!({ "group": "Missing" }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn service_changes_breakpoint_group_enabled_state() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        create_group(&mut service, 4, "Loops");

        let response = send(
            &mut service,
            request(
                5,
                "set_breakpoint_group_enabled",
                serde_json::json!({ "name": "Loops", "enabled": false }),
            ),
        );

        assert_eq!(response["result"]["name"], "Loops");
        assert_eq!(response["result"]["enabled"], false);
        assert_eq!(response["result"]["breakpoint_count"], 0);
    }

    #[test]
    fn disabling_a_group_is_reflected_in_its_breakpoints() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        create_group(&mut service, 4, "Outputs");

        send(
            &mut service,
            request(
                5,
                "add_breakpoint",
                serde_json::json!({
                    "group": "Outputs",
                    "breakpoint": { "type": "category", "category": "output" }
                }),
            ),
        );

        send(
            &mut service,
            request(
                6,
                "set_breakpoint_group_enabled",
                serde_json::json!({ "name": "Outputs", "enabled": false }),
            ),
        );

        let listed = send(
            &mut service,
            request(
                7,
                "list_breakpoints",
                serde_json::json!({ "group": "Outputs" }),
            ),
        );

        assert_eq!(listed["result"][0]["enabled"], true);
        assert_eq!(listed["result"][0]["group_enabled"], false);
    }

    #[test]
    fn service_rejects_toggling_unknown_group() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(
                4,
                "set_breakpoint_group_enabled",
                serde_json::json!({ "name": "Missing", "enabled": false }),
            ),
        );

        assert_eq!(response["error"]["code"], -32602);
    }

    // -- Breakpoint hits ------------------------------------------------------

    #[test]
    fn service_reports_no_hits_before_execution() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");

        let response = send(
            &mut service,
            request(4, "get_breakpoint_hits", serde_json::json!({})),
        );

        assert_eq!(response["result"]["hits"], serde_json::json!([]));
        assert!(response["result"].get("position").is_some());
    }

    #[test]
    fn service_state_includes_breakpoint_hit_fields() {
        let mut service = StudioProtocolService::new();
        prepare_session(&mut service, "show(1)");
        send(
            &mut service,
            request(
                4,
                "add_breakpoint",
                serde_json::json!({
                    "breakpoint": { "type": "category", "category": "output" }
                }),
            ),
        );

        let response = send(&mut service, request(5, "continue", serde_json::json!({})));

        assert!(response["result"]["breakpoint_hits"].is_array());
        assert!(response["result"].get("last_breakpoint_position").is_some());
    }
}

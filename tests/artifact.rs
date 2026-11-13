use rcompiler::artifact::{ARTIFACT_FORMAT_VERSION, ArtifactError, CompiledArtifact};
use rcompiler::{compile, evaluator};

// Artifact serialization and deserialization tests.

#[test]
fn compiled_artifact_serializes_and_deserializes_successfully() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let statements = compile(source).expect("Program should compile");
    let artifact = CompiledArtifact::new(statements);

    let json = artifact
        .to_json()
        .expect("Artifact should serialize successfully");

    let restored =
        CompiledArtifact::from_json(&json).expect("Artifact should deserialize successfully");

    assert_eq!(restored.format_version, ARTIFACT_FORMAT_VERSION);
    assert_eq!(
        format!("{:?}", restored.statements),
        format!("{:?}", artifact.statements)
    );
}

#[test]
fn compiled_artifact_rejects_invalid_json() {
    let result = CompiledArtifact::from_json("{ invalid json }");

    assert!(matches!(result, Err(ArtifactError::InvalidJson(_))));
}

#[test]
fn compiled_artifact_rejects_unsupported_format_versions() {
    let json = r#"{
        "format_version": 999,
        "statements": []
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(matches!(
        result,
        Err(ArtifactError::UnsupportedVersion {
            expected: ARTIFACT_FORMAT_VERSION,
            found: 999
        })
    ));
}

#[test]
fn compiled_artifact_rejects_unknown_top_level_fields() {
    let json = r#"{
        "format_version": 1,
        "statements": [],
        "unexpected_metadata": true
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(
        matches!(result, Err(ArtifactError::InvalidJson(_))),
        "Unknown artifact fields must not be silently accepted"
    );
}

#[test]
fn source_and_compiled_artifact_produce_identical_execution_histories() {
    let source = r#"
        set(score, 100)
        set(score, score + 50)
        show(score)
    "#;

    let source_statements = compile(source).expect("Source should compile");

    let source_actions =
        evaluator::evaluate(&source_statements).expect("Source program should execute");

    let artifact = CompiledArtifact::new(source_statements);

    let json = artifact.to_json().expect("Artifact should serialize");

    let restored = CompiledArtifact::from_json(&json).expect("Artifact should deserialize");

    let artifact_actions =
        evaluator::evaluate(&restored.statements).expect("Compiled artifact should execute");

    assert_eq!(
        format!("{:?}", source_actions),
        format!("{:?}", artifact_actions),
        "Source and compiled artifact execution histories should match"
    );
}

// Artifact edge-case tests.

#[test]
fn empty_compiled_artifact_round_trips_successfully() {
    let artifact = CompiledArtifact::new(Vec::new());

    let json = artifact.to_json().expect("Empty artifact should serialize");

    let restored = CompiledArtifact::from_json(&json).expect("Empty artifact should deserialize");

    assert_eq!(restored.format_version, ARTIFACT_FORMAT_VERSION);
    assert!(restored.statements.is_empty());
}

#[test]
fn compiled_artifact_rejects_missing_format_version() {
    let json = r#"{
        "statements": []
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(matches!(result, Err(ArtifactError::InvalidJson(_))));
}

#[test]
fn compiled_artifact_rejects_missing_statements() {
    let json = r#"{
        "format_version": 1
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(matches!(result, Err(ArtifactError::InvalidJson(_))));
}

#[test]
fn compiled_artifact_rejects_incorrect_statements_type() {
    let json = r#"{
        "format_version": 1,
        "statements": "not an array"
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(matches!(result, Err(ArtifactError::InvalidJson(_))));
}

// Runtime safety tests for compiled artifacts.

fn execute_artifact(source: &str) -> Result<Vec<rcompiler::evaluator::GameAction>, String> {
    let statements = compile(source).map_err(|error| error.to_string())?;

    let artifact = CompiledArtifact::new(statements);

    let json = artifact.to_json().map_err(|error| error.to_string())?;

    let restored = CompiledArtifact::from_json(&json).map_err(|error| error.to_string())?;

    evaluator::evaluate(&restored.statements)
}

#[test]
fn compiled_artifact_stops_infinite_while_loop() {
    let source = r#"
        set(count, 0)

        while (true)
            set(count, count + 1)
        end
    "#;

    let result = execute_artifact(source);

    assert!(
        result.is_err(),
        "Infinite loops must be stopped when executing compiled artifacts"
    );

    assert!(
        result
            .unwrap_err()
            .contains("maximum execution steps exceeded"),
        "Expected the execution step limit to stop the loop"
    );
}

#[test]
fn compiled_artifact_stops_excessive_function_recursion() {
    let source = r#"
        define(loop_forever)
            loop_forever()
        end

        loop_forever()
    "#;

    let result = execute_artifact(source);

    assert!(
        result.is_err(),
        "Excessive recursion must be stopped when executing compiled artifacts"
    );

    assert!(
        result
            .unwrap_err()
            .contains("Maximum function call depth exceeded"),
        "Expected the function call depth limit to stop recursion"
    );
}

#[test]
fn compiled_artifact_executes_normal_loop_successfully() {
    let source = r#"
        set(count, 0)

        repeat(5)
            set(count, count + 1)
        end

        show(count)
    "#;

    let result = execute_artifact(source);

    assert!(
        result.is_ok(),
        "A normal loop should execute successfully from a compiled artifact"
    );
}

#[test]
fn compiled_artifact_executes_normal_function_successfully() {
    let source = r#"
        define(greet)
            show("Hello from Sema!")
        end

        greet()
    "#;

    let result = execute_artifact(source);

    assert!(
        result.is_ok(),
        "A normal function should execute successfully from a compiled artifact"
    );
}

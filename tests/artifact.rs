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

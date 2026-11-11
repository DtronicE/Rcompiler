use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rcompiler::artifact::CompiledArtifact;
use rcompiler::evaluator::{self, GameAction};
use rcompiler::{compile_file_with_diagnostics, run_file};

fn print_usage() {
    println!("SEMA — Simple, expressive programming for interactive worlds");
    println!();
    println!("Usage:");
    println!("  sema run <file.sm|file.sema>  Execute a source or compiled program");
    println!("  sema check <file.sm>          Check a program without executing it");
    println!("  sema build <file.sm>          Compile a program into an artifact");
}

fn print_action(action: &GameAction, index: usize) {
    let (action, location) = match action {
        GameAction::Located { action, location } => (action.as_ref(), Some(location)),
        other => (other, None),
    };

    print!("{:03} | ", index);

    match action {
        GameAction::Located { .. } => print!("NESTED LOCATION EVENT"),
        GameAction::VariableCreated { name, value } => {
            print!("VARIABLE CREATED | {} = {:?}", name, value);
        }
        GameAction::VariableUpdated { name, value } => {
            print!("VARIABLE UPDATED | {} = {:?}", name, value);
        }
        GameAction::Show { value } => print!("SHOW | {:?}", value),
        GameAction::ConditionEvaluated { result } => {
            print!("CONDITION EVALUATED | {}", result);
        }
        GameAction::Move {
            direction,
            distance,
        } => {
            print!("PLAYER MOVES | {:?} by {}", direction, distance);
        }
        GameAction::LoopStarted { count } => {
            print!("LOOP STARTED | {} repetitions", count);
        }
        GameAction::LoopIteration { iteration, total } => {
            print!("LOOP ITERATION | {} of {}", iteration, total);
        }
        GameAction::LoopEnded { completed } => {
            print!("LOOP ENDED | completed: {}", completed);
        }
        GameAction::WhileStarted => print!("WHILE LOOP STARTED"),
        GameAction::WhileIteration { iteration } => {
            print!("WHILE ITERATION | {}", iteration);
        }
        GameAction::WhileEnded { completed } => {
            print!("WHILE LOOP ENDED | completed: {}", completed);
        }
        GameAction::FunctionDefined { name } => {
            print!("FUNCTION DEFINED | {}", name);
        }
        GameAction::FunctionCalled { name } => {
            print!("FUNCTION CALLED | {}", name);
        }
        GameAction::FunctionReturned { name, value } => {
            print!("FUNCTION RETURNED | {} = {:?}", name, value);
        }
        GameAction::FunctionEnded { name } => {
            print!("FUNCTION ENDED | {}", name);
        }
    }

    if let Some(location) = location {
        println!(" | LINE {} | COLUMN {}", location.line, location.column);
    } else {
        println!();
    }
}

fn validate_source_file(path: &Path, command: &str) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("File '{}' does not exist.", path.display()));
    }

    if !path.is_file() {
        return Err(format!("'{}' is not a file.", path.display()));
    }

    let extension = path.extension().and_then(|extension| extension.to_str());

    let valid_extension = match command {
        "run" => matches!(extension, Some("sm" | "sema")),
        "check" | "build" => extension == Some("sm"),
        _ => false,
    };

    if !valid_extension {
        return Err(match command {
            "run" => format!(
                "Invalid program file '{}'. Sema execution accepts .sm source files and .sema compiled artifacts.",
                path.display()
            ),
            _ => format!(
                "Invalid source file '{}'. Sema {} requires a .sm source file.",
                path.display(),
                command
            ),
        });
    }

    Ok(())
}

fn execute_actions(actions: &[GameAction]) -> ExitCode {
    println!("========== EXECUTION EVENTS ==========\n");

    for (index, action) in actions.iter().enumerate() {
        print_action(action, index + 1);
    }

    println!("\n========== EXECUTION COMPLETED ==========");
    println!("Total events: {}", actions.len());

    ExitCode::SUCCESS
}

fn execute_compiled_file(path: &Path) -> Result<Vec<GameAction>, String> {
    let source = fs::read_to_string(path).map_err(|error| {
        format!(
            "Could not read compiled artifact '{}': {}",
            path.display(),
            error
        )
    })?;

    let artifact = CompiledArtifact::from_json(&source)
        .map_err(|error| format!("Could not load compiled artifact: {}", error))?;

    evaluator::evaluate(&artifact.statements)
        .map_err(|error| format!("Runtime execution failed:\n{}", error))
}

fn execute_file(path: &Path) -> ExitCode {
    println!("Running {}...\n", path.display());

    let result = match path.extension().and_then(|extension| extension.to_str()) {
        Some("sm") => run_file(path).map_err(|error| error.to_string()),
        Some("sema") => execute_compiled_file(path),
        _ => unreachable!("File extension was already validated"),
    };

    match result {
        Ok(actions) => execute_actions(&actions),
        Err(error) => {
            eprintln!("\n========== EXECUTION FAILED ==========");
            eprintln!("{}", error);
            ExitCode::FAILURE
        }
    }
}

fn check_file(path: &Path) -> ExitCode {
    println!("Checking {}...\n", path.display());

    match compile_file_with_diagnostics(path) {
        Ok(_) => {
            println!("Sema check successful.");
            println!("No compilation errors found.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Compilation failed:");
            eprintln!("{}", error);
            ExitCode::FAILURE
        }
    }
}

fn build_file(path: &Path) -> ExitCode {
    println!("Building {}...\n", path.display());

    let statements = match compile_file_with_diagnostics(path) {
        Ok(statements) => statements,
        Err(error) => {
            eprintln!("Build failed:");
            eprintln!("{}", error);
            return ExitCode::FAILURE;
        }
    };

    let statement_count = statements.len();
    let artifact = CompiledArtifact::new(statements);

    let serialized = match artifact.to_json() {
        Ok(json) => json,
        Err(error) => {
            eprintln!("Build failed:");
            eprintln!("Could not serialize compiled program: {}", error);
            return ExitCode::FAILURE;
        }
    };

    let output_path: PathBuf = path.with_extension("sema");

    if let Err(error) = fs::write(&output_path, serialized) {
        eprintln!("Build failed:");
        eprintln!(
            "Could not write compiled artifact '{}': {}",
            output_path.display(),
            error
        );
        return ExitCode::FAILURE;
    }

    println!("Build successful.");
    println!("Compiled artifact: {}", output_path.display());
    println!("Format version: {}", artifact.format_version);
    println!("Compiled statements: {}", statement_count);

    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.len() == 1 && matches!(args[0].as_str(), "help" | "--help" | "-h") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args.is_empty() {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args.len() != 2 {
        eprintln!("Error: Expected a command and one program file.\n");
        print_usage();
        return ExitCode::FAILURE;
    }

    let command = &args[0];
    let path = Path::new(&args[1]);

    if !matches!(command.as_str(), "run" | "check" | "build") {
        eprintln!("Error: Unknown command '{}'.\n", command);
        print_usage();
        return ExitCode::FAILURE;
    }

    if let Err(error) = validate_source_file(path, command) {
        eprintln!("Error: {}", error);
        return ExitCode::FAILURE;
    }

    match command.as_str() {
        "run" => execute_file(path),
        "check" => check_file(path),
        "build" => build_file(path),
        _ => unreachable!(),
    }
}

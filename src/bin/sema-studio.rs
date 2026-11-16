use rcompiler::studio_protocol::{JSON_RPC_VERSION, StudioProtocolService};
use serde_json::Value;
use std::io::{self, BufRead, BufWriter, Write};

fn is_valid_exit_request(line: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return false;
    };

    let Some(object) = value.as_object() else {
        return false;
    };

    if object.get("jsonrpc").and_then(Value::as_str) != Some(JSON_RPC_VERSION) {
        return false;
    }

    if object.get("method").and_then(Value::as_str) != Some("exit") {
        return false;
    }

    if object
        .get("id")
        .is_some_and(|id| !id.is_string() && !id.is_number())
    {
        return false;
    }

    if object
        .get("params")
        .is_some_and(|params| !params.is_object() && !params.is_array())
    {
        return false;
    }

    true
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();

    let mut output = BufWriter::new(stdout.lock());
    let mut service = StudioProtocolService::new();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                eprintln!("Studio service input error: {error}");
                break;
            }
        };

        if line.trim().is_empty() {
            continue;
        }

        let is_exit = is_valid_exit_request(&line);

        if let Some(response) = service.handle_json_line(&line) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }

        if is_exit {
            break;
        }
    }

    Ok(())
}

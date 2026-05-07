mod common;

use std::process::Command;

fn backend_available() -> Option<String> {
    if let Ok(path) = std::env::var("SM_BACKEND_PATH") {
        if !path.is_empty() {
            let p = std::path::Path::new(&path);
            if p.join("pyproject.toml").exists() {
                return Some(path);
            }
        }
    }
    let candidates = [
        "/home/louis/projets/sm2/project",
        "../project",
        ".",
    ];
    for c in &candidates {
        let p = std::path::Path::new(c);
        if p.join("pyproject.toml").exists() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

fn run_cli(args: &[&str]) -> Option<serde_json::Value> {
    let backend = backend_available()?;
    let data_dir = std::path::Path::new(&backend).join("sm_data");
    let output = Command::new("uv")
        .args(["run", "python", "-m", "sm.cli"])
        .args(args)
        .env("SM_DATA_DIR", &data_dir)
        .current_dir(&backend)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str(trimmed).ok()
}

#[test]
fn test_backend_speaker_list_json_is_valid() {
    match run_cli(&["speaker", "--json", "list"]) {
        Some(v) => {
            assert_eq!(v["ok"], true, "speaker list --json should return ok: true");
            assert!(v["speakers"].is_array(), "should have speakers array");
        }
        None => {
            eprintln!("Skipping: backend not available");
        }
    }
}

#[test]
fn test_backend_speaker_list_stdout_first_line_is_json() {
    let backend = match backend_available() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not available");
            return;
        }
    };
    let data_dir = std::path::Path::new(&backend).join("sm_data");
    let output = Command::new("uv")
        .args(["run", "python", "-m", "sm.cli", "speaker", "--json", "list"])
        .env("SM_DATA_DIR", &data_dir)
        .current_dir(&backend)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .expect("Failed to run speaker list");
    let stdout = String::from_utf8_lossy(&output.stdout);
    for (i, line) in stdout.lines().enumerate() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            match serde_json::from_str::<serde_json::Value>(trimmed) {
                Ok(_) => return,
                Err(e) => {
                    panic!(
                        "Line {} of stdout ({} bytes) is not valid JSON: {}\nLine content: {:?}\nFull stdout: {:?}",
                        i + 1,
                        trimmed.len(),
                        e,
                        trimmed,
                        stdout,
                    );
                }
            }
        }
    }
    panic!("No output on stdout");
}

#[test]
fn test_backend_cli_commands_produce_valid_json() {
    let backend = match backend_available() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not available");
            return;
        }
    };
    let data_dir = std::path::Path::new(&backend).join("sm_data");

    let commands: &[&[&str]] = &[
        &["speaker", "--json", "list"],
    ];

    for args in commands {
        let output = Command::new("uv")
            .args(["run", "python", "-m", "sm.cli"])
            .args(*args)
            .env("SM_DATA_DIR", &data_dir)
            .current_dir(&backend)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .output()
            .unwrap_or_else(|e| panic!("Failed to run '{}': {}", args.join(" "), e));

        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();

        let parsed: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
            let stderr = String::from_utf8_lossy(&output.stderr);
            panic!(
                "Command 'sm {}' produced invalid JSON on stdout.\n\
                 Parse error: {}\n\
                 Stdout (first 1000 chars): {:?}\n\
                 Stderr (first 1000 chars): {:?}",
                args.join(" "),
                e,
                &stdout[..1000.min(stdout.len())],
                &stderr[..1000.min(stderr.len())],
            );
        });

        assert!(
            parsed["ok"].as_bool().unwrap_or(false),
            "Command 'sm {}' returned ok: false\nstdout: {:?}",
            args.join(" "),
            stdout,
        );

        eprintln!(
            "OK: sm {} -> {} keys in result",
            args.join(" "),
            parsed.as_object().map(|o| o.len()).unwrap_or(0),
        );
    }
}

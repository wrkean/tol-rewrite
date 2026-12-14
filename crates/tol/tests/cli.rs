use std::{fs, path::PathBuf, process::Command};

fn temp_program(name: &str, source: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("tol_cli_{name}_{}.tol", std::process::id()));
    fs::write(&path, source).expect("write test program");
    path
}

fn run_tol(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tol"))
        .args(args)
        .output()
        .expect("run tol")
}

#[test]
fn runs_a_program() {
    let path = temp_program("hello", "std.io.isulatln(\"Kumusta mundo!\")\n");
    let output = run_tol(&["takbo", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "Kumusta mundo!"
    );
}

#[test]
fn reports_runtime_errors_with_nonzero_exit() {
    let path = temp_program("runtime_error", "ang x = \"a\" - 1\n");
    let output = run_tol(&["takbo", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("hindi pwede"), "{stderr}");
}

#[test]
fn reports_missing_files() {
    let output = run_tol(&["takbo", "/tmp/wala-talaga-ito.tol"]);
    assert!(!output.status.success());
}

#[test]
fn requires_a_subcommand() {
    let output = run_tol(&[]);
    assert!(!output.status.success());
}

#[test]
fn prints_version() {
    let output = run_tol(&["--version"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("tol"));
}

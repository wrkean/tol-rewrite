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
    let path = temp_program("hello", "isulatln(\"Kumusta mundo!\")\n");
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

#[test]
fn prints_help() {
    let output = run_tol(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("takbo"));
}

#[test]
fn takbo_requires_a_path() {
    let output = run_tol(&["takbo"]);
    assert!(!output.status.success());
}

#[test]
fn reports_compile_errors_with_nonzero_exit() {
    let path = temp_program("compile_error", "ang Teksto = 1\nang teksto = 2\n");
    let output = run_tol(&["takbo", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("malaki/maliit"), "{stderr}");
}

#[test]
fn repl_evaluates_input() {
    use std::{io::Write, process::Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_tol"))
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn repl");

    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"ang x = 1\nx + 1\n")
        .expect("write input");
    let output = child.wait_with_output().expect("wait for repl");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains('2'),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn runs_programs_with_imports() {
    let dir = std::env::temp_dir().join(format!("tol_cli_imports_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("main.tol"),
        "kunin my_lib\nisulatln(\"{}\", my_lib.doble(21))\n",
    )
    .unwrap();
    fs::write(
        dir.join("my_lib.tol"),
        "paraan doble(n):\n    ibalik n * 2\n",
    )
    .unwrap();

    let output = run_tol(&["takbo", dir.join("main.tol").to_str().unwrap()]);
    let _ = fs::remove_dir_all(&dir);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "42");
}

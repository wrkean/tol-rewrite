use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn examples_match_expected_output() {
    let root = workspace_root();
    let examples = root.join("examples");
    let expected = examples.join("expected");

    let mut names: Vec<String> = fs::read_dir(&examples)
        .expect("examples dir")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().is_some_and(|ext| ext == "tol") {
                Some(path.file_stem()?.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no examples found");

    for name in names {
        let program = examples.join(format!("{name}.tol"));
        let expected_output = fs::read_to_string(expected.join(format!("{name}.out")))
            .unwrap_or_else(|_| panic!("missing expected output for `{name}`"));
        let input = fs::read_to_string(expected.join(format!("{name}.in"))).unwrap_or_default();

        let workdir =
            std::env::temp_dir().join(format!("tol_example_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&workdir);
        fs::create_dir_all(&workdir).expect("workdir");

        let mut child = Command::new(env!("CARGO_BIN_EXE_tol"))
            .arg("takbo")
            .arg(&program)
            .current_dir(&workdir)
            .env("TOL_EXAMPLE", "mabuhay")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run tol");

        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("write stdin");
        let output = child.wait_with_output().expect("wait for tol");
        let _ = fs::remove_dir_all(&workdir);

        assert!(
            output.status.success(),
            "`{name}` failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected_output,
            "output mismatch for `{name}`"
        );
    }
}

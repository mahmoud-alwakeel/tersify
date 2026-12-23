//! Integration tests: run the real `tersify` binary like a user would.
//! Cargo builds it first and tells us where it is via CARGO_BIN_EXE_tersify.

use std::io::Write;
use std::process::{Command, Output, Stdio};

const LOG: &str = "tests/inputs/flutter_build.log";
const EXPECTED: &str = "tests/expected/flutter_build.out";

fn tersify(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tersify"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("could not start tersify");
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn shrinks_a_file() {
    let out = tersify(&[LOG], b"");
    assert!(out.status.success());
    let expected = std::fs::read_to_string(EXPECTED).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

#[test]
fn reads_stdin() {
    let log = std::fs::read(LOG).unwrap();
    let out = tersify(&[], &log);
    let expected = std::fs::read_to_string(EXPECTED).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

#[test]
fn stats_go_to_stderr() {
    let out = tersify(&["--stats", LOG], b"");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with("tersify: 39 -> 12 lines"),
        "got: {stderr}"
    );
    // stdout must stay clean, so `cmd | tersify --stats > out.txt` still works
    let expected = std::fs::read_to_string(EXPECTED).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

#[test]
fn survives_invalid_utf8() {
    let out = tersify(&[], b"ok\n\xff\xfe broken bytes\nok\n");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("broken bytes"));
}

#[test]
fn missing_file_is_an_error() {
    let out = tersify(&["does-not-exist.log"], b"");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("does-not-exist.log"), "got: {stderr}");
}

#[test]
fn keep_similar_turns_off_merging() {
    let log = b"Compiling a\nCompiling b\nCompiling c\nCompiling d\n";
    let short = tersify(&[], log);
    assert_eq!(
        String::from_utf8_lossy(&short.stdout),
        "Compiling a\n... (2 similar lines)\nCompiling d\n"
    );
    let full = tersify(&["--keep-similar"], log);
    assert_eq!(full.stdout, log);
}

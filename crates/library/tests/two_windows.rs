//! Two Studio processes on one data folder. The file has one test, because the test starts itself
//! again as each process.

use std::env;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use studio_formats::Draft;
use studio_library::{Work, keep_work, kept_work};

const CUP: &str = "STUDIO_TEST_CUP";

/// Starts a Studio that keeps the unsaved format `cup`, or keeps nothing when `cup` is empty.
/// It stays open until its input closes.
fn window(home: &Path, cup: &str) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "two_windows_keep_the_work_of_both",
            "--nocapture",
        ])
        .env("PVPRANK_STUDIO_HOME", home)
        .env(CUP, cup)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut lines = out.by_ref().lines();
    assert!(lines.any(|line| line.unwrap() == "kept"));
    (child, out)
}

fn close((mut window, _out): (Child, BufReader<ChildStdout>)) {
    drop(window.stdin.take());
    assert!(window.wait().unwrap().success());
}

#[test]
fn two_windows_keep_the_work_of_both() {
    if let Ok(cup) = env::var(CUP) {
        kept_work().unwrap();
        let draft = Draft {
            name: cup.clone(),
            ..Draft::default()
        };
        let work = [Work { draft, saved: None }];
        keep_work(if cup.is_empty() { &[] } else { &work }).unwrap();
        println!("\nkept");
        std::io::stdin().read_line(&mut String::new()).unwrap();
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let first = window(home.path(), "First");
    let second = window(home.path(), "Second");
    close(window(home.path(), ""));
    close(second);
    close(first);
    // SAFETY: this process has one test, and no other thread reads the environment.
    unsafe { env::set_var("PVPRANK_STUDIO_HOME", home.path()) };
    let names =
        |work: Vec<Work>| -> Vec<String> { work.into_iter().map(|w| w.draft.name).collect() };
    assert_eq!(names(kept_work().unwrap()), ["Second", "First"]);
    // The next start has the work of both in one file.
    assert_eq!(names(kept_work().unwrap()), ["Second", "First"]);
    assert!(!home.path().join("unsaved-2.json").exists());
}

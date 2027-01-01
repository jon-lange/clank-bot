#![cfg(test)]

use clank::brain::memory::Memory;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn clank(home: &Path, words: &[&str], typed: &str) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_clank"));
    command.args(words).env("CLANK_HOME", home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut running = command.spawn().unwrap();
    let _ = running.stdin.take().unwrap().write_all(typed.as_bytes());
    let done = running.wait_with_output().unwrap();
    String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr)
}

#[test]
fn the_terminal_lists_his_notes_and_forgets_one_only_after_a_yes() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(clank(home.path(), &["notes"], ""), "He has no notes yet.\n");
    let path = home.path().join("data/memory.json");
    let told = ["likes tea", "is allergic to nuts", "password is jam4tea"].map(str::to_owned);
    Memory::open(path.clone()).unwrap().keep_and_drop([], told, &[], Some("Sam")).unwrap();
    let left = || Memory::open(path.clone()).unwrap().facts().len();
    let listed = clank(home.path(), &["notes"], "");
    assert!(listed.contains("2  is allergic to nuts (from Sam, today)\n3  likes tea"), "{listed}");
    assert!(!listed.contains("jam4tea"));
    assert!(clank(home.path(), &["notes", "forget", "3"], "no\n").ends_with("Kept it.\n") && left() == 3);
    assert!(clank(home.path(), &["notes", "forget", "9"], "yes\n").contains("There is no note 9") && left() == 3);
    let gone = clank(home.path(), &["notes", "forget", "3"], "yes\n");
    assert!(gone.starts_with("likes tea (from Sam, today)") && gone.ends_with("It's gone.\n") && left() == 2);
}

#![cfg(test)]

use clank::config::HOME;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

fn start(settings: &[u8]) -> (bool, String) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join(".env"), settings).unwrap();
    start_in(folder.path())
}

fn start_in(folder: &Path) -> (bool, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_clank")).arg("help").env("CLANK_HOME", folder).output().unwrap();
    (done.status.success(), String::from_utf8(done.stderr).unwrap())
}

#[test]
fn he_does_not_start_when_a_setting_would_be_missed_and_names_only_the_line() {
    let lines: [&[u8]; 16] = [
        b"export CLANK_STACKCHAN=on-secret",
        b"CLANK_STACKCHAN: on-secret",
        b"CLANK_STACKCHAN on-secret",
        b"CLANK_STACKCHAN",
        b"clank_stackchan=on-secret",
        b"  Clank_StackChan = on-secret",
        b"CLANK_STAKCHAN=on-secret",
        b"CLANK-STACKCHAN=on-secret",
        b"CLNK_STACKCHAN=on-secret",
        b"\"CLANK_STACKCHAN\"=on-secret",
        "CLANK_STACKCHAN\u{200b}=on-secret".as_bytes(),
        b"CLANK_GADGET_LAMP_ADDRESS=secret",
        b"CLANK_HOUSE_KEY=secret-caf\xe9",
        b"# caf\xe9 secret",
        b"# secret\rCLANK_STACKCHAN=on\r",
        b"CLANK_AI=grok\rCLANK_STACKCHAN=on",
    ];
    for line in lines {
        let shown = String::from_utf8_lossy(line);
        let (started, said) = start(&[b"# mine\r\n\nXAI_API_KEY=secret\n", line, b"\nCLANK_CHAT=on\n"].concat());
        assert!(!started, "{shown} was passed over");
        assert!(said.contains("Line 4 of .env") && said.trim().lines().count() == 1, "{shown}: {said}");
        assert!(!said.contains("secret") && !said.to_lowercase().contains("stackchan"), "{shown}: {said}");
    }
    let wide: Vec<u8> = "CLANK_STACKCHAN=on\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    for start_of_file in [&b""[..], b"\xff\xfe"] {
        assert!(start(&[start_of_file, &wide].concat()).1.contains("Line 1 of .env"));
    }
}

#[test]
fn he_does_not_start_when_the_settings_are_there_but_closed() {
    let folder = tempfile::tempdir().unwrap();
    assert!(start_in(folder.path()).0, "without a settings file he starts in the demo");
    std::fs::create_dir(folder.path().join(".env")).unwrap();
    let (started, said) = start_in(folder.path());
    assert!(!started && said.contains("can't read .env"), "{said}");
}

#[test]
fn every_setting_he_reads_or_we_describe_is_accepted() {
    let files = ["ls-files", ".env.example", "README.md", "docs", "scripts", "crates/clank/src"];
    let list = Command::new("git").args(files).current_dir(HOME).output().unwrap();
    let mut names = std::collections::BTreeSet::new();
    for file in String::from_utf8(list.stdout).unwrap().lines() {
        let text = std::fs::read(Path::new(HOME).join(file)).unwrap();
        let text = String::from_utf8_lossy(&text).into_owned();
        let words = text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
        names.extend(words.filter(|word| word.starts_with("CLANK_") && !word.ends_with('_')).map(str::to_owned));
    }
    assert!(names.len() > 40 && names.contains("CLANK_VISITORS_PORT"), "{names:?}");
    for name in names {
        let (started, said) = start(format!("{name}=1\n").as_bytes());
        assert!(started, "{name}: {said}");
    }
}

#[test]
fn settings_that_worked_before_still_start_him() {
    let old = "\u{feff}# Clank's own notes\r\n  # export CLANK_AI=grok\n\nCLANK_WHISPER=base.en\nCLANK_RIVALS=off\n\
        CLANK_WAKE = \"off\"\nCLANK_GADGET_coffee bar_URL=http://x/CLANK_\nCLANK_FRIEND_PIP_2_KEY=k\n\
        GROK_BOT_CLANK_URL=u\nGROK_BOT_STACKCHAN_KEY=k\nPATH_OF_MINE=/clank_/x\nsome words\n";
    let example = include_str!("../../../.env.example");
    let from_windows = format!("\u{feff}{}", example.replace('\n', "\r\n"));
    for text in [old, example, &example[..example.len() - 1], &from_windows, ""] {
        let (started, said) = start(text.as_bytes());
        assert!(started, "{said}");
    }
}

#[test]
fn a_later_line_never_switches_the_stackchan_off_in_silence() {
    for later in ["CLANK_STACKCHAN=off", " CLANK_STACKCHAN = \"OFF\"", "CLANK_STACKCHAN="] {
        let (started, said) = start(format!("CLANK_STACKCHAN=on\n# more\n{later}\n").as_bytes());
        assert!(!started && said.contains("Line 3 of .env"), "{later}: {said}");
    }
    for fine in
        ["CLANK_STACKCHAN=off\nCLANK_STACKCHAN=on\n", "CLANK_STACKCHAN=\n#CLANK_STACKCHAN=on\nCLANK_STACKCHAN=off\n"]
    {
        let (started, said) = start(fine.as_bytes());
        assert!(started, "{fine}: {said}");
    }
}

#[cfg(unix)]
fn unreadable_secret() -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(b"secret\xe9".into())
}

#[cfg(windows)]
fn unreadable_secret() -> OsString {
    let letters: Vec<u16> = "secret".encode_utf16().chain([0xd800]).collect();
    std::os::windows::ffi::OsStringExt::from_wide(&letters)
}

#[test]
fn an_unreadable_letter_outside_the_file_neither_stops_him_nor_shows_a_key() {
    let folder = tempfile::tempdir().unwrap();
    let mut clank = Command::new(env!("CARGO_BIN_EXE_clank"));
    clank.arg("help").env("CLANK_HOME", folder.path()).env("XAI_API_KEY", unreadable_secret());
    let done = clank.output().unwrap();
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success() && !said.contains("secret"), "{said}");
}

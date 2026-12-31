use crate::Plain;
use anyhow::Result;
use std::path::Path;

const SETTINGS: [&str; 39] = [
    "CLANK_AI",
    "CLANK_MODEL",
    "CLANK_OWN_URL",
    "CLANK_OWN_MODEL",
    "CLANK_OWN_KEY",
    "CLANK_OWN_NAME",
    "CLANK_CHARACTER",
    "CLANK_VOICE",
    "CLANK_WAKE",
    "CLANK_CHAT",
    "CLANK_QUIET",
    "CLANK_CODER_OWNER",
    "CLANK_CODER_FOLDER",
    "CLANK_CODER_WITH",
    "CLANK_CODER_ROBOT",
    "CLANK_HOUSE_URL",
    "CLANK_HOUSE_KEY",
    "CLANK_HOUSE_DEVICES",
    "CLANK_VISITORS",
    "CLANK_VISITORS_PORT",
    "CLANK_PHONE_SCREEN",
    "CLANK_PHONE_PORT",
    "CLANK_STACKCHAN",
    "CLANK_STACKCHAN_PORT",
    "CLANK_NOTICE",
    "CLANK_LIVELY",
    "CLANK_FOLLOW",
    "CLANK_FIND_TALKER",
    "CLANK_PAN_ZERO",
    "CLANK_TILT_ZERO",
    "CLANK_PAN_BACKWARDS",
    "CLANK_TILT_BACKWARDS",
    "CLANK_SCREEN_FLIPPED",
    "CLANK_CAMERA_FLIPPED",
    "CLANK_MOTORS_PORT",
    "CLANK_PORT",
    "CLANK_LINK_PORT",
    "CLANK_HOME",
    "CLANK_ROBOT",
];
const NO_LONGER_USED: [&str; 2] = ["CLANK_RIVALS", "CLANK_WHISPER"];

fn is_setting(name: &str) -> bool {
    let is_one_of = |kind: &str, parts: &[&str]| {
        name.strip_prefix(kind).is_some_and(|rest| parts.iter().any(|part| rest.ends_with(part)))
    };
    SETTINGS.contains(&name)
        || NO_LONGER_USED.contains(&name)
        || is_one_of("CLANK_GADGET_", &["_URL", "_KEY", "_TOOLS"])
        || is_one_of("CLANK_FRIEND_", &["_URL", "_KEY"])
}

fn would_be_missed(line: &str) -> bool {
    if line.trim().contains(['\0', '\r']) {
        return true;
    }
    let (name, has_value) = line.split_once('=').map_or((line, false), |(name, _)| (name, true));
    let (name, loud) = (name.trim(), name.to_uppercase());
    let is_ours = !name.starts_with("GROK_BOT_") && (loud.contains("CLANK_") || loud.contains("STACKCHAN"));
    !name.starts_with('#') && is_ours && !(has_value && is_setting(name))
}

pub fn pair(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    (!name.trim_start().starts_with('#')).then(|| (name.trim(), value.trim().trim_matches(['"', '\''])))
}

pub fn wants_stackchan(value: &str) -> bool {
    !value.is_empty() && !value.eq_ignore_ascii_case("off")
}

fn switched_off_again(text: &str) -> Option<usize> {
    let mut was_on = false;
    text.lines().position(|line| {
        let Some(("CLANK_STACKCHAN", value)) = pair(line) else { return false };
        std::mem::replace(&mut was_on, wants_stackchan(value)) && !was_on
    })
}

pub fn read(file: &Path) -> Result<String> {
    let bytes = match std::fs::read(file) {
        Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        other => other.map_err(|_| Plain::error("Clank can't read .env, so he did not start."))?,
    };
    let text = std::str::from_utf8(&bytes).map_err(|problem| {
        let line = bytes.iter().take(problem.valid_up_to()).filter(|byte| **byte == b'\n').count() + 1;
        Plain::error(format!("Line {line} of .env has a letter that isn't UTF-8 text, so Clank did not start."))
    })?;
    let text = text.trim_start_matches('\u{feff}');
    if let Some(before) = text.lines().position(would_be_missed) {
        let line = before + 1;
        return Err(Plain::error(format!(
            "Line {line} of .env isn't a setting Clank knows, so he did not start; .env.example shows how to write them."
        )));
    }
    if let Some(before) = switched_off_again(text) {
        let line = before + 1;
        return Err(Plain::error(format!(
            "Line {line} of .env switches off what an earlier line switched on, so Clank did not start; keep one of the two."
        )));
    }
    Ok(text.into())
}

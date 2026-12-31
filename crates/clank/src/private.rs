use anyhow::Result;
use std::fs::File;
use std::path::Path;

#[cfg(unix)]
pub fn create(path: &Path) -> Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    Ok(File::options().write(true).create(true).truncate(true).mode(0o600).open(path)?)
}

#[cfg(windows)]
pub fn create(path: &Path) -> Result<File> {
    let file = File::create(path)?;
    windows::only_for_this_account(path)?;
    Ok(file)
}

#[cfg(windows)]
mod windows {
    use crate::Plain;
    use anyhow::Result;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::LazyLock;

    static ACCOUNT: LazyLock<Option<String>> = LazyLock::new(|| {
        let shown = Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().ok()?;
        account(&String::from_utf8_lossy(&shown.stdout)).map(str::to_owned)
    });

    fn account(shown: &str) -> Option<&str> {
        shown.trim().rsplit('"').nth(1).filter(|id| id.starts_with("S-1-"))
    }

    fn close(path: &Path) -> Option<()> {
        let only = format!("*{}:F", ACCOUNT.as_ref()?);
        let mut icacls = Command::new("icacls");
        icacls.arg(path).args(["/inheritance:r", "/grant:r", &only]).stdout(Stdio::null()).stderr(Stdio::null());
        icacls.status().ok()?.success().then_some(())
    }

    pub fn only_for_this_account(path: &Path) -> Result<()> {
        close(path).ok_or_else(|| {
            Plain::error("I can't keep my files private in this folder. Move it into your own user folder on drive C.")
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_account_is_known_by_its_number_whatever_its_name_is() {
            assert_eq!(account("\"pc\\sam \"\"s\"\" lee\",\"S-1-5-21-1-2-3-1001\"\r\n"), Some("S-1-5-21-1-2-3-1001"));
            assert_eq!(account("\"pc\\sam\",\"nothing\"\r\n"), None);
            assert_eq!(account(""), None);
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
pub fn is_private(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o077 == 0
}

#[cfg(test)]
#[cfg(windows)]
pub fn is_private(path: &Path) -> bool {
    let shown = std::process::Command::new("icacls").arg(path).output().unwrap();
    let shown = String::from_utf8_lossy(&shown.stdout).to_lowercase();
    let allowed: Vec<_> = shown.lines().filter(|line| line.contains(":(")).collect();
    let me = format!("\\{}:(f)", std::env::var("USERNAME").unwrap().to_lowercase());
    allowed.len() == 1 && allowed[0].contains(&me)
}

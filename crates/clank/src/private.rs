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
    use std::os::windows::fs::OpenOptionsExt;
    const WRITE_AND_PROTECT: u32 = 0x4006_0000;
    const NOBODY_READS_ALONG: u32 = 0;
    let mut file = File::options();
    file.write(true).create(true).truncate(true).access_mode(WRITE_AND_PROTECT).share_mode(NOBODY_READS_ALONG);
    let mut file = file.open(path)?;
    only_for_this_account(&mut file).map_err(|problem| {
        eprintln!("{}: {problem}", path.display());
        crate::Plain::error("I can't keep my files private in this folder. Move it into your own user folder.")
    })?;
    Ok(file)
}

#[cfg(windows)]
fn only_for_this_account(file: &mut File) -> std::io::Result<()> {
    use windows_permissions::constants::{SeObjectType::SE_FILE_OBJECT, SecurityInformation};
    use windows_permissions::{LocalBox, SecurityDescriptor, utilities, wrappers};
    let me = utilities::current_process_sid()?.to_string();
    let only_mine: LocalBox<SecurityDescriptor> = format!("D:P(A;;FA;;;{me})").parse()?;
    let replaced = SecurityInformation::Dacl | SecurityInformation::ProtectedDacl;
    wrappers::SetSecurityInfo(file, SE_FILE_OBJECT, replaced, None, None, only_mine.dacl(), None)?;
    let kept = wrappers::GetSecurityInfo(file, SE_FILE_OBJECT, SecurityInformation::Dacl)?;
    if keeps_others_out(&kept, &me) { Ok(()) } else { Err(std::io::Error::other("this drive lets others read it")) }
}

#[cfg(windows)]
fn keeps_others_out(rules: &windows_permissions::SecurityDescriptor, me: &str) -> bool {
    const WINDOWS_ITSELF: &str = "S-1-5-18";
    const ADMINISTRATORS: &str = "S-1-5-32-544";
    let trusted = |who: &windows_permissions::Sid| [me, WINDOWS_ITSELF, ADMINISTRATORS].contains(&&*who.to_string());
    rules.dacl().is_some_and(|rules| {
        (0..rules.len()).all(|at| rules.get_ace(at).and_then(|rule| rule.sid()).is_some_and(trusted))
    })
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
    use windows_permissions::constants::{SeObjectType, SecurityInformation};
    use windows_permissions::{utilities, wrappers};
    let rules = wrappers::GetNamedSecurityInfo(path, SeObjectType::SE_FILE_OBJECT, SecurityInformation::Dacl).unwrap();
    keeps_others_out(&rules, &utilities::current_process_sid().unwrap().to_string())
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;
    use windows_permissions::{LocalBox, SecurityDescriptor};

    #[test]
    fn a_drive_that_ignores_his_rules_is_noticed() {
        const ME: &str = "S-1-5-21-1-2-3-1001";
        let private = |rules: &str| {
            let rules: LocalBox<SecurityDescriptor> = rules.replace("ME", ME).parse().unwrap();
            keeps_others_out(&rules, ME)
        };
        for kept in ["D:P(A;;FA;;;ME)", "D:(A;;FA;;;ME)(A;;FA;;;SY)(A;;FA;;;BA)"] {
            assert!(private(kept), "{kept}");
        }
        for open in ["O:ME", "D:(A;;FA;;;WD)", "D:(A;;FA;;;ME)(A;;FR;;;BU)", "D:(A;;FR;;;S-1-5-21-1-2-3-1002)"] {
            assert!(!private(open), "{open}");
        }
    }

    #[test]
    fn in_a_folder_open_to_everyone_his_file_is_private_or_not_written() {
        use windows_permissions::constants::{SeObjectType::SE_FILE_OBJECT, SecurityInformation};
        use windows_permissions::wrappers::SetNamedSecurityInfo;
        let folder = tempfile::tempdir().unwrap();
        let open: LocalBox<SecurityDescriptor> = "D:P(A;OICI;FA;;;WD)".parse().unwrap();
        let replaced = SecurityInformation::Dacl | SecurityInformation::ProtectedDacl;
        SetNamedSecurityInfo(folder.path(), SE_FILE_OBJECT, replaced, None, None, open.dacl(), None).unwrap();
        std::fs::write(folder.path().join("other"), "").unwrap();
        assert!(!is_private(&folder.path().join("other")));
        let his = folder.path().join("his");
        assert!(create(&his).is_err() || is_private(&his));
    }
}

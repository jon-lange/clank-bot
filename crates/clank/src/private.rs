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
    use windows_permissions::constants::{SeObjectType, SecurityInformation};
    use windows_permissions::{LocalBox, SecurityDescriptor, utilities, wrappers};
    let only_mine: LocalBox<SecurityDescriptor> =
        format!("D:P(A;;FA;;;{})", utilities::current_process_sid()?).parse()?;
    let replaced = SecurityInformation::Dacl | SecurityInformation::ProtectedDacl;
    wrappers::SetSecurityInfo(file, SeObjectType::SE_FILE_OBJECT, replaced, None, None, only_mine.dacl(), None)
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
    let rules = rules.dacl().unwrap();
    let only = rules.get_ace(0).unwrap();
    rules.len() == 1 && only.sid() == Some(&*utilities::current_process_sid().unwrap())
}

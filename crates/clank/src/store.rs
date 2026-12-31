use crate::faults::Step;
use crate::private;
use anyhow::Result;
use serde::{Serialize, de::DeserializeOwned};
use std::io::{ErrorKind, Write};
use std::path::Path;

const SHORTEST_SECRET: usize = 32;

pub fn load<T: Serialize + DeserializeOwned + Default>(path: &Path) -> Result<T> {
    let mut held = T::default();
    refresh(path, &mut held)?;
    Ok(held)
}

pub fn refresh<T: Serialize + DeserializeOwned + Default>(path: &Path, held: &mut T) -> Result<()> {
    let bytes = match std::fs::read(path) {
        Err(missing) if missing.kind() == ErrorKind::NotFound => {
            *held = T::default();
            return Ok(());
        }
        other => other?,
    };
    match serde_json::from_slice(&bytes) {
        Ok(saved) => *held = saved,
        Err(problem) => {
            let aside = path.with_extension("damaged");
            std::fs::rename(path, &aside)?;
            write_private(path, &serde_json::to_vec_pretty(held)?)?;
            eprintln!(
                "{}: {} was damaged ({problem}). It is kept as {}.",
                Step::Memory,
                path.display(),
                aside.display()
            );
        }
    }
    Ok(())
}

pub fn update<T: Serialize + DeserializeOwned + Default, R>(
    path: &Path,
    held: &mut T,
    change: impl FnOnce(&mut T) -> R,
) -> Result<R> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let turn = std::fs::File::create(path.with_extension("lock"))?;
    turn.lock()?;
    refresh(path, held)?;
    let changed = change(held);
    write_private(path, &serde_json::to_vec_pretty(held)?)?;
    Ok(changed)
}

pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let fresh = path.with_extension("new");
    let mut file = private::create(&fresh)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    Ok(std::fs::rename(fresh, path)?)
}

pub fn random() -> Result<f32> {
    let bits = getrandom::u32().map_err(|problem| anyhow::anyhow!("no random numbers: {problem}"))?;
    Ok((bits >> 8) as f32 / (1u32 << 24) as f32)
}

pub fn random_hex(bytes: usize) -> Result<String> {
    let mut random = vec![0u8; bytes];
    getrandom::fill(&mut random).map_err(|problem| anyhow::anyhow!("no random numbers: {problem}"))?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn secret(path: &Path) -> Result<String> {
    if let Ok(known) = std::fs::read_to_string(path)
        && known.trim().len() >= SHORTEST_SECRET
    {
        return Ok(known.trim().into());
    }
    let fresh = random_hex(32)?;
    write_private(path, fresh.as_bytes())?;
    Ok(fresh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_private_and_stays_the_same() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data/key.txt");
        let first = secret(&path).unwrap();
        assert!(first.len() >= 40 && first == secret(&path).unwrap());
        assert!(private::is_private(&path));
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_he_carries_on() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("memory.json");
        for damage in ["{oops", "", "[\"tea\""] {
            std::fs::write(&path, damage).unwrap();
            assert_eq!(load::<Vec<String>>(&path).unwrap(), [""; 0]);
            assert_eq!(std::fs::read_to_string(path.with_extension("damaged")).unwrap(), damage);
        }
        std::fs::write(&path, "{oops").unwrap();
        let mut held = vec!["tea".to_owned()];
        update(&path, &mut held, |held| held.push("milk".into())).unwrap();
        assert_eq!(load::<Vec<String>>(&path).unwrap(), ["tea", "milk"]);
    }
}

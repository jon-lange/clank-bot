use crate::config::Key;
use crate::{Plain, store};
use anyhow::{Context, Result};
use rcgen::{CertificateParams, DnType, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::path::PathBuf;
use std::sync::Arc;
use subtle::ConstantTimeEq;

const FIXED_NAME: &str = "clank.local-body";
const FIRST_LINE: &str = "clank-body 1";
const ENDING: &str = ".pairing";
const KEY_LETTERS: usize = 64;
const LONGEST_NAME: usize = 30;

#[derive(Clone)]
pub struct Pairs {
    folder: PathBuf,
}

impl Pairs {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn certificate(&self) -> PathBuf {
        self.folder.join("certificate.pem")
    }

    fn certificate_key(&self) -> PathBuf {
        self.folder.join("certificate-key.pem")
    }

    pub fn pairing(&self, name: &str) -> PathBuf {
        self.folder.join("bodies").join(format!("{name}{ENDING}"))
    }

    fn key(&self, name: &str) -> Option<Key> {
        let kept = std::fs::read_to_string(self.pairing(name)).ok()?;
        kept.lines().nth(2).filter(|key| key.len() == KEY_LETTERS).map(Key::new)
    }

    fn certify(&self) -> Result<()> {
        if self.certificate().exists() && self.certificate_key().exists() {
            return Ok(());
        }
        let key = KeyPair::generate()?;
        let mut wanted = CertificateParams::new(vec![FIXED_NAME.to_owned()])?;
        wanted.distinguished_name.push(DnType::CommonName, FIXED_NAME);
        let certificate = wanted.self_signed(&key)?;
        store::write_private(&self.certificate_key(), key.serialize_pem().as_bytes())?;
        store::write_private(&self.certificate(), certificate.pem().as_bytes())
    }

    pub fn pair(&self, name: &str, address: &str) -> Result<()> {
        let plain = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        if name.is_empty() || name.len() > LONGEST_NAME || !name.chars().all(plain) {
            return Err(Plain::error("Give the body a short name of small letters, digits and dashes, such as desk."));
        }
        self.certify()?;
        let (key, certificate) = (store::random_hex(KEY_LETTERS / 2)?, std::fs::read_to_string(self.certificate())?);
        let pairing = format!("{FIRST_LINE}\n{address}\n{key}\n{}\n", certificate.trim().replace('\r', ""));
        store::write_private(&self.pairing(name), pairing.as_bytes())
    }

    pub fn cancel(&self, name: &str) -> Result<()> {
        if !self.names().iter().any(|known| known == name) {
            return Err(Plain::error(format!("No body is called {name}.")));
        }
        Ok(std::fs::remove_file(self.pairing(name))?)
    }

    pub fn names(&self) -> Vec<String> {
        let files = std::fs::read_dir(self.folder.join("bodies")).into_iter().flatten().flatten();
        let names = files.filter_map(|file| Some(file.file_name().to_str()?.strip_suffix(ENDING)?.to_owned()));
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    pub fn whose(&self, given: &Key) -> Option<String> {
        let mut found = None;
        for name in self.names() {
            let kept = self.key(&name);
            if kept.is_some_and(|kept| kept.reveal().as_bytes().ct_eq(given.reveal().as_bytes()).into()) {
                found = Some(name);
            }
        }
        found
    }

    pub fn lock(&self) -> Result<Arc<ServerConfig>> {
        let missing = "Pair a body first. docs/stackchan.md shows how.";
        let read = |path: PathBuf| std::fs::read(path).map_err(|_| Plain::error(missing));
        let certificate = CertificateDer::from_pem_slice(&read(self.certificate())?).context("the certificate")?;
        let key = PrivateKeyDer::from_pem_slice(&read(self.certificate_key())?).context("the certificate's key")?;
        let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![certificate], key)?;
        Ok(Arc::new(config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn every_body_has_its_own_private_key_and_can_be_cancelled_alone() {
        let folder = tempfile::tempdir().unwrap();
        let pairs = Pairs::new(folder.path().join("stackchan"));
        assert!(pairs.lock().is_err_and(|problem| problem.to_string().contains("Pair a body first")));
        pairs.pair("desk", "wss://192.0.2.1:8769/botstack/v1").unwrap();
        let certificate = std::fs::read(pairs.certificate()).unwrap();
        pairs.pair("shelf", "wss://x").unwrap();
        assert_eq!(std::fs::read(pairs.certificate()).unwrap(), certificate, "the first body no longer trusts him");
        assert_eq!(pairs.names(), ["desk", "shelf"]);
        for path in [pairs.pairing("desk"), pairs.certificate_key()] {
            assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
        }
        let whole = std::fs::read_to_string(pairs.pairing("desk")).unwrap();
        let lines: Vec<_> = whole.lines().collect();
        assert_eq!(lines[..2], ["clank-body 1", "wss://192.0.2.1:8769/botstack/v1"]);
        assert!(lines[2].len() == 64 && lines[3] == "-----BEGIN CERTIFICATE-----");
        assert!(whole.ends_with("\n-----END CERTIFICATE-----\n") && !whole.contains("PRIVATE") && whole.len() < 4096);
        let key = |name: &str| pairs.key(name).unwrap();
        let (desk, shelf) = (key("desk"), key("shelf"));
        assert_eq!([pairs.whose(&desk), pairs.whose(&shelf)], [Some("desk".into()), Some("shelf".into())]);
        pairs.cancel("desk").unwrap();
        assert_eq!([pairs.whose(&desk), pairs.whose(&shelf)], [None, Some("shelf".into())]);
        assert!(pairs.cancel("desk").is_err() && pairs.lock().is_ok());
        pairs.pair("shelf", "wss://x").unwrap();
        assert_eq!(pairs.whose(&shelf), None, "the old key still works");
        std::fs::write(pairs.pairing("empty"), "clank-body 1\nwss://x\n\n").unwrap();
        assert_eq!(pairs.whose(&Key::new("")), None);
    }

    #[test]
    fn a_name_cannot_leave_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let pairs = Pairs::new(folder.path().into());
        for name in ["", "../desk", "Desk", "a b", "a.b", &"a".repeat(31)] {
            assert!(pairs.pair(name, "wss://x").is_err() && pairs.cancel(name).is_err(), "{name}");
        }
        assert!(pairs.names().is_empty());
    }
}

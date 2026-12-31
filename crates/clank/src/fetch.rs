use crate::sent::{self, Kind, To};
use crate::store::write_private;
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

const LONGEST_SILENCE: Duration = Duration::from_secs(20);
const LONGEST_DOWNLOAD: Duration = Duration::from_secs(600);

pub struct Remote {
    pub page: &'static str,
    pub file: &'static str,
    pub fingerprint: &'static str,
}

fn genuine(bytes: &[u8], fingerprint: &str) -> bool {
    let found: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    found == fingerprint
}

impl Remote {
    pub fn bytes(&self, folder: &Path) -> Result<Vec<u8>> {
        self.bytes_from("https://huggingface.co", folder, LONGEST_DOWNLOAD)
    }

    fn bytes_from(&self, site: &str, folder: &Path, longest: Duration) -> Result<Vec<u8>> {
        let path = folder.join(self.file);
        if let Ok(bytes) = std::fs::read(&path)
            && genuine(&bytes, self.fingerprint)
        {
            return Ok(bytes);
        }
        let url = format!("{site}/{}/{}", self.page, self.file);
        let request = ureq::get(url).config().timeout_connect(Some(LONGEST_SILENCE));
        let request = request.timeout_recv_response(Some(LONGEST_SILENCE)).timeout_recv_body(Some(longest));
        sent::note(Kind::Download.to(To::HuggingFace), site);
        let mut answer = request.build().call()?;
        let bytes = answer.body_mut().with_config().limit(64 << 20).read_to_vec()?;
        anyhow::ensure!(genuine(&bytes, self.fingerprint), "{} is not the file it should be", self.file);
        if let Err(problem) = write_private(&path, &bytes) {
            println!("saving {}: {problem:#}", path.display());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const HELLO: Remote = Remote {
        page: "a/page",
        file: "hello.gz",
        fingerprint: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    fn site(answers: &'static [&'static str]) -> String {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", door.local_addr().unwrap());
        std::thread::spawn(move || {
            for answer in answers {
                let mut visitor = door.accept().unwrap().0;
                assert!(visitor.read(&mut [0; 2048]).unwrap() > 0);
                let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", answer.len());
                visitor.write_all((head + answer).as_bytes()).unwrap();
            }
        });
        address
    }

    #[test]
    fn a_file_is_fetched_once_and_again_only_when_it_is_damaged() {
        let folder = tempfile::tempdir().unwrap();
        let site = site(&["hello", "hello"]);
        for damaged in [false, false, true, false, false] {
            if damaged {
                std::fs::write(folder.path().join("hello.gz"), "hel").unwrap();
            }
            assert_eq!(HELLO.bytes_from(&site, folder.path(), LONGEST_DOWNLOAD).unwrap(), b"hello");
        }
    }

    #[test]
    fn a_wrong_file_is_refused_and_not_kept() {
        let folder = tempfile::tempdir().unwrap();
        assert!(HELLO.bytes_from(&site(&["hellp"]), folder.path(), LONGEST_DOWNLOAD).is_err());
        assert!(!folder.path().join("hello.gz").exists());
    }

    #[test]
    fn a_download_that_stalls_is_given_up() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", door.local_addr().unwrap());
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let folder = tempfile::tempdir().unwrap();
            tell.send(HELLO.bytes_from(&site, folder.path(), Duration::from_millis(200)).is_err())
        });
        let mut visitor = door.accept().unwrap().0;
        assert!(visitor.read(&mut [0; 2048]).unwrap() > 0);
        visitor.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhel").unwrap();
        assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(true));
    }

    #[test]
    fn a_good_file_is_used_even_when_it_cannot_be_saved() {
        let not_a_folder = tempfile::NamedTempFile::new().unwrap();
        let found = HELLO.bytes_from(&site(&["hello"]), not_a_folder.path(), LONGEST_DOWNLOAD);
        assert_eq!(found.unwrap(), b"hello");
    }
}

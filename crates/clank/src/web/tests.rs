use super::{Line, ask};
use crate::sent::{Kind, To, count};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn answers_on(line: &TcpStream) -> Option<()> {
    let mut reader = BufReader::new(line);
    loop {
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).ok().filter(|read| *read > 0)?;
            if let Some((_, size)) = header.to_lowercase().split_once("content-length:") {
                length = size.trim().parse().ok()?;
            }
            if header.trim().is_empty() {
                break;
            }
        }
        std::io::Read::read_exact(&mut reader, &mut vec![0; length]).ok()?;
        (&*line).write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}").ok()?;
    }
}

pub fn a_server_that_counts_its_lines() -> (String, Arc<AtomicUsize>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", door.local_addr().unwrap());
    let lines = Arc::new(AtomicUsize::new(0));
    let opened = lines.clone();
    std::thread::spawn(move || {
        for line in door.incoming().flatten() {
            opened.fetch_add(1, Ordering::Relaxed);
            std::thread::spawn(move || answers_on(&line));
        }
    });
    (url, lines)
}

#[test]
fn a_question_asked_afresh_takes_a_new_line_and_counts_as_sent() {
    let (url, lines) = a_server_that_counts_its_lines();
    let words = Kind::Words.to(To::CodingAgent);
    let asks = |line| {
        let mut answer = ask(line, words, &url, &[], &serde_json::json!({})).unwrap();
        answer.body_mut().read_to_string().unwrap();
        lines.load(Ordering::Relaxed)
    };
    assert_eq!([asks(Line::Kept), asks(Line::Kept), asks(Line::Fresh)], [1, 1, 2]);
    assert_eq!(count(words), 3);
}

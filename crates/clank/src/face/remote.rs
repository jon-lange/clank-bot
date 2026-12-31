use crate::body::Body;
use crate::character::Character;
use crate::config::Config;
use crate::face::{Canvas, Face, SCREEN};
use crate::lock;
use crate::robot::Shared;
use crate::sent::{self, Kind, Reach, To};
use anyhow::Result;
use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use image::codecs::jpeg::JpegEncoder;
use qrcode::QrCode;
use qrcode::render::unicode::Dense1x2;
use std::net::UdpSocket;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

const PAGE: &str = include_str!("remote.html");
const FRESH: Duration = Duration::from_millis(60);
const STEP: Duration = Duration::from_millis(33);
const COUNTED_EVERY: Duration = Duration::from_secs(600);
const QUALITY: u8 = 85;

struct Picture {
    face: Face,
    canvas: Canvas,
    started: Instant,
    last: Option<(Instant, Vec<u8>)>,
    counted: Option<Instant>,
}

impl Picture {
    fn take(&mut self, robot: &Shared) -> Result<Vec<u8>> {
        if self.counted.is_none_or(|counted| counted.elapsed() >= COUNTED_EVERY) {
            self.counted = Some(Instant::now());
            sent::begins(Kind::Face.to(To::Screen), Reach::Home);
        }
        if let Some((when, jpeg)) = &self.last
            && when.elapsed() < FRESH
        {
            return Ok(jpeg.clone());
        }
        self.face.draw(&mut self.canvas, &robot.view(), self.started.elapsed().as_secs_f64());
        let colors: Vec<u8> = self.canvas.pixels().flat_map(|pixel| pixel.to_be_bytes().into_iter().skip(1)).collect();
        let (width, height) = self.canvas.size();
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, QUALITY).encode(
            &colors,
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgb8,
        )?;
        self.last = Some((Instant::now(), jpeg.clone()));
        Ok(jpeg)
    }
}

#[derive(Clone)]
struct Screen {
    robot: Arc<Shared>,
    picture: Arc<Mutex<Picture>>,
}

async fn needs_key(State(key): State<Arc<str>>, request: Request, next: Next) -> Result<Response, StatusCode> {
    let given = request.uri().path().split('/').nth(1).unwrap_or_default();
    let allowed = bool::from(given.as_bytes().ct_eq(key.as_bytes()));
    if allowed { Ok(next.run(request).await) } else { Err(StatusCode::NOT_FOUND) }
}

async fn face(State(screen): State<Screen>) -> Result<Response, StatusCode> {
    let drawn = tokio::task::spawn_blocking(move || lock(&screen.picture).take(&screen.robot)).await;
    let jpeg = drawn.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "no-store")], jpeg).into_response())
}

async fn touch(State(screen): State<Screen>, _: Path<String>) -> StatusCode {
    screen.robot.touch();
    StatusCode::NO_CONTENT
}

pub fn routes(robot: Arc<Shared>, shown: Face, key: &str) -> Result<Router> {
    let canvas = Canvas::new(SCREEN, 1.0)?;
    let picture = Picture { face: shown, canvas, started: Instant::now(), last: None, counted: None };
    let page = || async { ([(header::REFERRER_POLICY, "no-referrer")], Html(PAGE)) };
    Ok(Router::new()
        .route("/{key}/", get(page))
        .route("/{key}/face.jpg", get(face))
        .route("/{key}/touch", post(touch))
        .with_state(Screen { robot, picture: Arc::new(Mutex::new(picture)) })
        .layer(from_fn_with_state(Arc::<str>::from(key), needs_key)))
}

pub fn home_address() -> String {
    let found = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
        socket.connect("192.0.2.1:9")?;
        socket.local_addr()
    });
    found.map_or_else(|_| "localhost".into(), |address| address.ip().to_string())
}

pub fn explain(config: &Config, key: &str) -> Result<()> {
    let address = format!("http://{}:{}/{key}/", home_address(), config.phone_port);
    let code = QrCode::new(&address)?.render::<Dense1x2>().build();
    println!("{code}\nScan this with the phone, on the same Wi-Fi: {address}");
    println!("Whoever has this address sees his face and what he says on it. Set the phone to never lock.");
    Ok(())
}

pub fn show(robot: &Arc<Shared>, config: &Config, character: &Character, awake: impl Fn() -> bool) {
    println!("{} is on your phone. For the address, run: clank screen", character.name);
    let mut body = Body::new(robot, config);
    let (_open, wait) = channel::<()>();
    while awake() {
        body.step(robot);
        if wait.recv_timeout(STEP) == Err(RecvTimeoutError::Disconnected) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::link::tests::free_port;
    use crate::bots::link::{Door, serve};
    use crate::robot::Event;
    use crate::robot::tests::robot;

    #[test]
    fn a_phone_with_the_key_shows_his_face_and_a_touch_starts_a_talk() {
        let folder = tempfile::tempdir().unwrap();
        let (clank, events, _, _) = robot(&folder, "");
        let port = free_port();
        let routes = routes(clank.shared.clone(), Face::default(), "secret").unwrap();
        let _server = serve(vec![Door::private(port, routes)]).unwrap();
        let url = |path: &str| format!("http://127.0.0.1:{port}/{path}");
        for path in ["", "wrong/", "wrong/face.jpg", "secret2/face.jpg", "secre/"] {
            assert!(ureq::get(url(path)).call().is_err(), "{path} opened without the key");
        }
        assert!(ureq::post(url("wrong/touch")).send_empty().is_err() && events.try_recv().is_err());
        assert!(ureq::get(url("secret/")).call().unwrap().body_mut().read_to_string().unwrap().contains("face.jpg"));
        let mut answer = ureq::get(url("secret/face.jpg")).call().unwrap();
        let drawn = image::load_from_memory(&answer.body_mut().read_to_vec().unwrap()).unwrap().to_rgb8();
        assert_eq!(drawn.dimensions(), (720, 720));
        assert!(drawn.pixels().filter(|pixel| pixel[0] > 220 && pixel[1] > 210).count() > 5000, "his eyes are missing");
        ureq::post(url("secret/touch")).send_empty().unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Talk)));
    }
    #[test]
    fn a_phone_with_the_key_can_never_turn_him_off() {
        let folder = tempfile::tempdir().unwrap();
        let (clank, events, _, _) = robot(&folder, "");
        let port = free_port();
        let routes = routes(clank.shared.clone(), Face::default(), "secret").unwrap();
        let _server = serve(vec![Door::private(port, routes)]).unwrap();
        let post = |path: &str, body: &str| {
            ureq::post(format!("http://127.0.0.1:{port}/secret/{path}")).send(body).map(|answer| answer.status())
        };
        for path in ["off", "turn_off", "poweroff", "hold", "panel", "quit", "touch/hold", "touch/off"] {
            assert!(post(path, "").is_err(), "{path} is open to a phone");
        }
        let began = Instant::now();
        for body in ["hold=2", "off", r#"{"x":360,"y":240,"held":true}"#] {
            post("touch?hold=2000&x=360&y=240", body).unwrap();
        }
        assert!(began.elapsed() < Duration::from_secs(5) && !clank.shared.goes_off());
        let asked: Vec<_> = events.try_iter().collect();
        assert!(asked.len() == 3 && asked.iter().all(|event| matches!(event, Event::Talk)));
        clank.shared.press_turn_off();
        assert!(clank.shared.goes_off(), "his own screen cannot turn him off either");
    }
}

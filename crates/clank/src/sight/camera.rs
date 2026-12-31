use crate::Plain;
use crate::computer::is_the_robot;
use crate::config::Config;
use crate::faults::Step;
use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};
use std::io::Read;

const LONGEST_SIDE: u32 = 1024;
const NO_CAMERA: &str = "I have no camera in this body, so I can't look at anything.";

pub type Frames = Box<dyn Iterator<Item = RgbImage> + Send>;

pub trait Camera: Send {
    fn photo(&mut self) -> Result<RgbImage>;
    fn watch(&mut self) -> Result<Frames>;
    fn is_there(&self) -> bool {
        true
    }
}

pub struct NoCamera;

impl Camera for NoCamera {
    fn photo(&mut self) -> Result<RgbImage> {
        Err(Plain::refusal(NO_CAMERA))
    }

    fn watch(&mut self) -> Result<Frames> {
        Err(Plain::refusal(NO_CAMERA))
    }

    fn is_there(&self) -> bool {
        false
    }
}

pub fn of(config: &Config) -> Box<dyn Camera> {
    if config.stackchan { Box::new(NoCamera) } else { Box::new(Lens { flipped: config.camera_flipped }) }
}

pub fn to_jpeg(photo: &RgbImage) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 85).encode_image(photo)?;
    Ok(bytes)
}

pub(crate) fn sized(photo: RgbImage) -> RgbImage {
    if photo.width().max(photo.height()) <= LONGEST_SIDE {
        return photo;
    }
    image::DynamicImage::from(photo)
        .resize(LONGEST_SIDE, LONGEST_SIDE, image::imageops::FilterType::Triangle)
        .into_rgb8()
}

pub struct Lens {
    pub flipped: bool,
}

#[cfg(any(target_os = "macos", target_arch = "x86_64"))]
mod webcam;

#[cfg(not(any(target_os = "macos", target_arch = "x86_64")))]
mod webcam {
    use crate::Plain;
    use crate::sight::camera::Frames;
    use anyhow::Result;
    use image::RgbImage;

    const LEFT_OUT: &str = "I can use a webcam only on a Mac, or on a PC with an Intel or AMD processor.";

    pub fn photo(_: bool) -> Result<RgbImage> {
        Err(Plain::error(LEFT_OUT))
    }

    pub fn watch(_: bool) -> Result<Frames> {
        Err(Plain::error(LEFT_OUT))
    }
}

const CAMERA_TROUBLE: &str = "I can't use the camera. Check its ribbon cable.";

fn turned(flipped: bool) -> [&'static str; 2] {
    ["--rotation", if flipped { "180" } else { "0" }]
}

impl Camera for Lens {
    fn photo(&mut self) -> Result<RgbImage> {
        if !is_the_robot() {
            return webcam::photo(self.flipped);
        }
        let arguments = ["-n", "-t", "800", "--width", "1024", "--height", "768", "-o", "-"];
        let mut command = std::process::Command::new("rpicam-still");
        let taken = command.args(arguments).args(turned(self.flipped)).output();
        let taken = taken.map_err(|_| Plain::error(CAMERA_TROUBLE))?;
        if !taken.status.success() {
            return Err(Plain::error(CAMERA_TROUBLE));
        }
        Ok(sized(image::load_from_memory(&taken.stdout)?.into_rgb8()))
    }

    fn watch(&mut self) -> Result<Frames> {
        if !is_the_robot() {
            return webcam::watch(self.flipped);
        }
        let size = ["--width", "1280", "--height", "720", "--mode", "2304:1296"];
        let arguments = ["-n", "-t", "0", "--framerate", "10", "--codec", "yuv420", "--flush", "-o", "-"];
        let mut command = std::process::Command::new("rpicam-vid");
        command.args(size).args(arguments).args(turned(self.flipped));
        Ok(Box::new(Stream::open(command, (1280, 720))?))
    }
}

pub struct Stream {
    camera: std::process::Child,
    pictures: std::process::ChildStdout,
    size: (u32, u32),
}

impl Stream {
    pub fn open(mut command: std::process::Command, size: (u32, u32)) -> Result<Self> {
        use std::process::Stdio;
        let mut camera = command.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn()?;
        let pictures = camera.stdout.take().ok_or_else(|| anyhow::anyhow!("the camera sends nothing"))?;
        Ok(Self { camera, pictures, size })
    }
}

impl Iterator for Stream {
    type Item = RgbImage;

    fn next(&mut self) -> Option<RgbImage> {
        let light = (self.size.0 * self.size.1) as usize;
        let mut frame = vec![0; light + light / 2];
        self.pictures.read_exact(&mut frame).ok()?;
        Some(colored(&frame, self.size))
    }
}

fn colored(frame: &[u8], (width, height): (u32, u32)) -> RgbImage {
    let (light, color) = frame.split_at((width * height) as usize);
    let (blue, red) = color.split_at(color.len() / 2);
    RgbImage::from_fn(width, height, |x, y| {
        let place = (y / 2 * (width / 2) + x / 2) as usize;
        let light = 1.164 * (f32::from(light[(y * width + x) as usize]) - 16.0);
        let (blue, red) = (f32::from(blue[place]) - 128.0, f32::from(red[place]) - 128.0);
        Rgb([light + 1.793 * red, light - 0.213 * blue - 0.533 * red, light + 2.112 * blue].map(|value| value as u8))
    })
}

impl Drop for Stream {
    fn drop(&mut self) {
        if self.camera.kill().and_then(|()| self.camera.wait()).is_err() {
            eprintln!("{}: the camera did not stop", Step::Watching);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_a_stackchan_no_camera_is_ever_opened() {
        use crate::config::Settings;
        let config = |text: &str| Config::from_settings(".".as_ref(), &Settings::parse(text));
        assert!(of(&config("")).is_there());
        let mut camera = of(&config("CLANK_STACKCHAN=on\nCLANK_NOTICE=on\nCLANK_FOLLOW=on\n"));
        assert!(!camera.is_there());
        assert!(Plain::is_refusal(&camera.photo().unwrap_err()) && camera.watch().is_err());
    }

    #[test]
    fn photos_are_made_small_enough_to_send() {
        let photo = sized(RgbImage::new(4000, 3000));
        assert_eq!(photo.dimensions(), (1024, 768));
        assert!(to_jpeg(&photo).unwrap().starts_with(&[0xff, 0xd8]));
        assert_eq!(sized(RgbImage::new(640, 480)).dimensions(), (640, 480));
    }

    #[cfg(unix)]
    #[test]
    fn a_stream_gives_whole_pictures_and_ends_when_the_camera_does() {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", r"printf 'aaaaaaaa\200\200\200\200bbbbbbbb\200\200\200\200aaa'"]);
        let frames: Vec<_> = Stream::open(command, (4, 2)).unwrap().map(RgbImage::into_raw).collect();
        assert_eq!(frames, [vec![94; 24], vec![95; 24]]);
    }

    #[test]
    fn colors_survive_the_camera() {
        let red = colored(&[63, 63, 63, 63, 102, 240], (2, 2));
        assert!(red.pixels().all(|pixel| pixel[0] > 245 && pixel[1] < 10 && pixel[2] < 10), "{red:?}");
    }

    #[cfg(unix)]
    #[test]
    fn closing_a_stream_stops_the_camera() {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "printf aaaaaa; exec sleep 60"]);
        let mut stream = Stream::open(command, (2, 2)).unwrap();
        let id = stream.camera.id();
        assert!(stream.next().is_some());
        drop(stream);
        let alive = std::process::Command::new("kill").args(["-0", &id.to_string()]).output().unwrap();
        assert!(!alive.status.success());
    }
}

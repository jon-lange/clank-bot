use clank::character::Character;
use clank::config::{Config, HOME, Settings};
use clank::face::panel::Panel;
use clank::face::{Canvas, Face, SCREEN};
use clank::robot::power;
use clank::state::{Card, Mood, Phase, Rest, Sender, View};
use std::io::Cursor;

const ACROSS: u32 = 4;
const SIZE: u32 = 480;
const GAP: u32 = 16;

fn views() -> [(&'static str, View); 16] {
    let speaks = |mood: Mood| View { phase: Phase::Speaking, mood, loudness: 0.3, ..View::default() };
    let card = |title: &str, text: &str, from| Some(Card { title: title.into(), text: text.into(), from });
    [
        ("clank", View { mood: Mood::Offended, caption: "A smart speaker. On MY desk.".into(), ..View::default() }),
        (
            "clank",
            View {
                mood: Mood::Curious,
                card: card("Finance asks", "Lunch is $64. Noon or one?", Sender::Bot),
                ..View::default()
            },
        ),
        ("clank", View { mood: Mood::Happy, phase: Phase::Speaking, loudness: 0.3, ..View::default() }),
        ("clank", View { clock: "08:15".into(), weather: "12°  rain".into(), watching: true, ..View::default() }),
        ("clank", View { phase: Phase::Thinking, ..View::default() }),
        ("clank", View { mood: Mood::Smug, caption: "Obviously I know that.".into(), ..View::default() }),
        (
            "juno",
            View {
                mood: Mood::Happy,
                card: card("Messages", "Sam: running ten minutes late", Sender::App),
                ..View::default()
            },
        ),
        ("pip", View { mood: Mood::Surprised, caption: "Is that a NEW stapler?".into(), ..View::default() }),
        ("pip", View { mood: Mood::Love, caption: "You finished it!".into(), ..View::default() }),
        ("clank", View { phase: Phase::Listening, loudness: 0.3, watching: true, ..View::default() }),
        (
            "clank",
            View {
                staff: "Finance: reading your statements".into(),
                busy: true,
                clock: "08:15".into(),
                weather: "12°  rain".into(),
                ..View::default()
            },
        ),
        (
            "clank",
            View {
                rest: Rest::Night,
                muted: true,
                clock: "22:41".into(),
                weather: "3°  clear".into(),
                ..View::default()
            },
        ),
        ("clank", speaks(Mood::Doubtful)),
        ("clank", speaks(Mood::Playful)),
        ("clank", speaks(Mood::Amused)),
        ("clank", speaks(Mood::Relieved)),
    ]
}

fn frames_until_it_shows(mood: Mood) -> u32 {
    match mood {
        Mood::Doubtful | Mood::Playful => 15,
        Mood::Amused => 22,
        Mood::Relieved => 60,
        _ => 0,
    }
}

fn draw_the_panel(target: &str) -> anyhow::Result<()> {
    let mut screen = Canvas::new(SCREEN, 1.0)?;
    let view = View { watching: true, ..View::default() };
    Panel::default().draw(&mut screen, &view, true);
    screen.save(target.as_ref())?;
    let words = power::goodbye(true);
    let card = Card { title: words.into(), text: String::new(), from: Sender::Clank };
    let view = View { card: Some(card), phase: Phase::Speaking, ..View::default() };
    Face::default().draw(&mut screen, &view, 9.0);
    screen.save(std::path::Path::new(target).with_extension("goodbye.png").as_ref())
}

fn main() -> anyhow::Result<()> {
    if std::env::args().nth(2).as_deref() == Some("panel") {
        return draw_the_panel(&std::env::args().nth(1).unwrap_or_default());
    }
    let target = std::env::args().nth(1).unwrap_or_else(|| "faces.png".into());
    let views = views();
    let down = (views.len() as u32).div_ceil(ACROSS);
    let mut sheet =
        image::RgbImage::from_pixel(ACROSS * (SIZE + GAP) - GAP, down * (SIZE + GAP) - GAP, [255; 3].into());
    let mut screen = Canvas::new(SCREEN, SIZE as f32 / SCREEN.0)?;
    for (index, (character, view)) in views.iter().enumerate() {
        let chosen = Settings::parse(&format!("CLANK_CHARACTER={character}"));
        let character = Character::load(&Config::from_settings(HOME.as_ref(), &chosen))?;
        let mut face = Face::new(character.color, false);
        if frames_until_it_shows(view.mood) > 0 {
            face.draw(&mut screen, &View::default(), 9.0 - 1.0 / 30.0);
        }
        (0..=frames_until_it_shows(view.mood)).for_each(|frame| {
            face.draw(&mut screen, view, 9.0 + f64::from(frame) / 30.0);
        });
        let (left, top) = (index as u32 % ACROSS * (SIZE + GAP), index as u32 / ACROSS * (SIZE + GAP));
        for (place, pixel) in screen.pixels().enumerate() {
            let [_, red, green, blue] = pixel.to_be_bytes();
            sheet.put_pixel(left + place as u32 % SIZE, top + place as u32 / SIZE, [red, green, blue].into());
        }
    }
    let mut png = Cursor::new(Vec::new());
    sheet.write_to(&mut png, image::ImageFormat::Png)?;
    std::fs::write(&target, png.into_inner())?;
    println!("Drew {target}");
    Ok(())
}

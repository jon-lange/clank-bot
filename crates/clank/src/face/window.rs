use crate::body::Body;
use crate::character::Character;
use crate::config::Config;
use crate::face::desk::{DESK, draw_desk, on_his_screen};
use crate::face::fit::{desk_on, on_desk, screen_height};
use crate::face::list;
use crate::face::panel::Panel;
use crate::face::{Canvas, Face, SCREEN};
use crate::neck::Neck;
use crate::robot::Shared;
use anyhow::Result;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use std::sync::Arc;
use std::time::Instant;

fn press(key: Key, robot: &Shared, neck: &mut Neck) {
    match key {
        Key::Space => robot.press_talk(),
        Key::M => robot.toggle_mute(),
        Key::C => robot.clear(),
        Key::Left => neck.nudge(-15.0, 0.0),
        Key::Right => neck.nudge(15.0, 0.0),
        Key::Up => neck.nudge(0.0, 6.0),
        Key::Down => neck.nudge(0.0, -6.0),
        _ => {}
    }
}

fn turned((x, y): (f32, f32)) -> (f32, f32) {
    (SCREEN.0 - x, SCREEN.1 - y)
}

pub fn show(
    robot: &Arc<Shared>,
    config: &Config,
    character: &Character,
    whole_robot: bool,
    awake: impl Fn() -> bool,
) -> Result<()> {
    let (size, scale) = if whole_robot { (DESK, 2.0) } else { (SCREEN, 1.0) };
    let shape = if whole_robot { desk_on(screen_height()) } else { SCREEN };
    let options = WindowOptions {
        borderless: !whole_robot,
        title: whole_robot,
        scale_mode: ScaleMode::AspectRatioStretch,
        ..WindowOptions::default()
    };
    let mut window = Window::new(&character.name, shape.0 as usize, shape.1 as usize, options)?;
    if whole_robot && cfg!(windows) {
        window.set_position(60, 0);
    }
    window.set_target_fps(30);
    window.set_cursor_visibility(whole_robot);
    let (mut screen, mut desk) = (Canvas::new(SCREEN, scale)?, Canvas::new(size, scale)?);
    let (mut face, mut body) = (Face::new(character.color, config.lively), Body::new(robot, config));
    let mut panel = Panel::default();
    robot.notes.show_on_his_own_screen();
    let mut pixels = Vec::new();
    while awake() && window.is_open() && !window.is_key_down(Key::Escape) {
        for key in window.get_keys_pressed(KeyRepeat::No) {
            press(key, robot, &mut body.neck);
        }
        let at = window.get_mouse_pos(MouseMode::Discard).and_then(|at| match (whole_robot, config.screen_flipped) {
            (true, _) => on_his_screen(&body.neck, on_desk(at, shape)),
            (false, flipped) => Some(if flipped { turned(at) } else { at }),
        });
        let touched = panel.step(robot, window.get_mouse_down(MouseButton::Left), at, Instant::now());
        let (view, now) = body.step(robot);
        if touched {
            face.touched(at.filter(|_| !whole_robot), now);
        }
        if panel.is_open() {
            panel.draw(&mut screen, &view, robot.on_own_pi());
        } else if let Some(page) = panel.notes() {
            list::draw(&mut screen, page, panel.held(), &view);
        } else {
            face.draw(&mut screen, &view, now);
        }
        let shown = if whole_robot {
            draw_desk(&mut desk, &screen, &body.neck);
            &desk
        } else {
            &screen
        };
        pixels.clear();
        pixels.extend(shown.pixels());
        if config.screen_flipped && !whole_robot {
            pixels.reverse();
        }
        window.update_with_buffer(&pixels, shown.size().0, shown.size().1)?;
    }
    Ok(())
}

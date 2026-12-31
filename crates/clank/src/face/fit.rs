use crate::face::desk::DESK;

const AROUND: f32 = 96.0;
const SMALLEST: f32 = 0.3;

pub fn desk_on(screen: Option<f32>) -> (f32, f32) {
    let scale = screen.map_or(1.0, |tall| ((tall - AROUND) / DESK.1).clamp(SMALLEST, 1.0));
    ((DESK.0 * scale).floor(), (DESK.1 * scale).floor())
}

pub fn on_desk((x, y): (f32, f32), window: (f32, f32)) -> (f32, f32) {
    (x * DESK.0 / window.0, y * DESK.1 / window.1)
}

#[cfg(target_os = "macos")]
pub fn screen_height() -> Option<f32> {
    let tall = core_graphics::display::CGDisplay::main().bounds().size.height;
    (tall > 0.0).then_some(tall as f32)
}

#[cfg(target_os = "linux")]
pub fn screen_height() -> Option<f32> {
    use x11rb::connection::Connection;
    let (display, screen) = x11rb::connect(None).ok()?;
    display.setup().roots.get(screen).map(|screen| f32::from(screen.height_in_pixels))
}

#[cfg(windows)]
pub fn screen_height() -> Option<f32> {
    let tall = winsafe::GetSystemMetrics(winsafe::co::SM::CYSCREEN);
    (tall > 0).then_some(tall as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_whole_window_fits_on_a_small_screen_and_keeps_its_shape() {
        for screen in [600.0, 720.0, 768.0, 800.0, 900.0] {
            let (wide, tall) = desk_on(Some(screen));
            assert!(tall + 80.0 <= screen, "{tall} is too tall for {screen}");
            assert!(tall > screen - 100.0, "{tall} is too small for {screen}");
            assert!((wide / tall - DESK.0 / DESK.1).abs() < 0.003, "{wide} by {tall}");
        }
    }

    #[test]
    fn a_big_or_unknown_screen_shows_him_in_full() {
        for screen in [None, Some(956.0), Some(1080.0), Some(2160.0)] {
            assert_eq!(desk_on(screen), DESK);
        }
    }

    #[test]
    fn a_click_in_a_smaller_window_means_the_same_place() {
        let window = desk_on(Some(768.0));
        let (x, y) = on_desk((window.0 / 2.0, window.1 / 4.0), window);
        assert!((x - DESK.0 / 2.0).abs() < 0.01 && (y - DESK.1 / 4.0).abs() < 0.01, "{x} and {y}");
        assert_eq!(on_desk((12.0, 34.0), DESK), (12.0, 34.0));
    }
}

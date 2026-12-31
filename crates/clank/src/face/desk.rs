use crate::face::canvas::{BLACK, CORAL, Canvas, Rgb, SCREEN, WHITE};
use crate::neck::Neck;
use tiny_skia::PathBuilder;

pub const DESK: (f32, f32) = (760.0, 860.0);
const WIDE: f32 = 266.0;
const SHELL: Rgb = [52, 53, 57];
const SHELL_DARK: Rgb = [34, 35, 38];
const WALL: Rgb = [208, 207, 203];

fn base(desk: &mut Canvas, color: Rgb) {
    let mut shape = PathBuilder::new();
    shape.move_to(150.0, 790.0);
    shape.cubic_to(162.0, 690.0, 186.0, 575.0, 252.0, 565.0);
    shape.line_to(508.0, 565.0);
    shape.cubic_to(574.0, 575.0, 598.0, 690.0, 610.0, 790.0);
    shape.close();
    desk.draw(shape, color, None);
}

pub fn on_his_screen(neck: &Neck, (x, y): (f32, f32)) -> Option<(f32, f32)> {
    let (left, top, across, down) = screen(neck);
    let at = ((x - left) / across * SCREEN.0, (y - top) / down * SCREEN.1);
    ((0.0..SCREEN.0).contains(&at.0) && (0.0..SCREEN.1).contains(&at.1)).then_some(at)
}

fn head(neck: &Neck) -> (f32, f32, f32) {
    let (pan, tilt) = neck.at();
    (380.0 + pan * 0.25, 58.0 - tilt * 2.0, pan.to_radians().cos())
}

fn screen(neck: &Neck) -> (f32, f32, f32, f32) {
    let (x, top, narrow) = head(neck);
    (x - WIDE / 2.0 * narrow, top + 136.0, WIDE * narrow, WIDE)
}

pub fn draw_desk(desk: &mut Canvas, face: &Canvas, neck: &Neck) {
    desk.clear(WALL);
    for x in [180.0, 286.0, 434.0, 540.0] {
        desk.rounded(x, 806.0, 40.0, 14.0, 3.0, BLACK);
    }
    desk.rounded(162.0, 786.0, 436.0, 24.0, 8.0, SHELL_DARK);
    base(desk, SHELL);
    desk.rounded(148.0, 784.0, 464.0, 9.0, 4.0, WHITE);
    desk.circle(380.0, 690.0, 29.0, SHELL_DARK, None);
    desk.circle(380.0, 690.0, 17.0, CORAL, None);
    desk.rounded(356.0, 440.0, 48.0, 128.0, 0.0, BLACK);
    let (pan, (x, top, narrow)) = (neck.at().0, head(neck));
    let ears = 199.0 * narrow;
    for side in [-1.0, 1.0] {
        let hidden = side * pan.to_radians().sin() * 20.0;
        desk.rounded(x + side * ears - 26.0 + hidden, top + 190.0, 52.0, 138.0, 16.0, SHELL_DARK);
    }
    desk.rounded(x - 180.0 * narrow, top, 360.0 * narrow, 456.0, 96.0, WHITE);
    desk.rounded(x - 173.0 * narrow, top + 7.0, 346.0 * narrow, 442.0, 90.0, SHELL);
    let eye = x + pan * 0.3;
    desk.circle(eye, top + 72.0, 39.0, WHITE, None);
    desk.circle(eye, top + 72.0, 33.0, SHELL_DARK, None);
    desk.circle(eye, top + 72.0, 20.0, BLACK, None);
    desk.rounded(x - 141.0 * narrow, top + 128.0, 282.0 * narrow, 282.0, 12.0, BLACK);
    let ((left, top, across, down), size) = (screen(neck), face.map.width() as f32);
    desk.image(&face.map, left, top, across / size, down / size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_lands_on_the_screen_wherever_his_head_points() {
        for (pan, tilt) in [(0.0, 0.0), (40.0, 10.0), (-55.0, -6.0)] {
            let mut neck = Neck::default();
            neck.face(pan, tilt);
            (0..300).for_each(|_| neck.step(1.0 / 30.0));
            let (mut desk, mut face) = (Canvas::new(DESK, 1.0).unwrap(), Canvas::new(SCREEN, 1.0).unwrap());
            face.clear(BLACK);
            face.rounded(100.0, 420.0, 200.0, 180.0, 0.0, [1, 250, 2]);
            draw_desk(&mut desk, &face, &neck);
            let pixels: Vec<u32> = desk.pixels().collect();
            let lit: Vec<_> = (0..pixels.len()).filter(|at| pixels[*at] == 0x0001_fa02).collect();
            assert!(lit.len() > 500);
            for at in lit {
                let (x, y) = on_his_screen(&neck, ((at % 760) as f32, (at / 760) as f32)).unwrap();
                assert!((95.0..305.0).contains(&x) && (415.0..605.0).contains(&y), "{x} and {y} at {pan}");
            }
            assert!(on_his_screen(&neck, (380.0, 700.0)).is_none() && on_his_screen(&neck, (5.0, 300.0)).is_none());
        }
    }
}

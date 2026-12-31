use std::sync::LazyLock;

static ROBOT: LazyLock<bool> = LazyLock::new(|| is_robot(std::env::var("CLANK_ROBOT").ok().as_deref(), &model()));

fn model() -> String {
    std::fs::read_to_string("/proc/device-tree/model").unwrap_or_default()
}

fn is_pi(model: &str) -> bool {
    model.starts_with("Raspberry Pi")
}

fn is_robot(told: Option<&str>, model: &str) -> bool {
    told.filter(|told| !told.is_empty()).map_or_else(|| is_pi(model), |told| told.eq_ignore_ascii_case("on"))
}

pub fn is_the_robot() -> bool {
    *ROBOT
}

fn is_only_his(only_his_face: bool, model: &str) -> bool {
    only_his_face && is_pi(model)
}

pub fn is_his_own_pi(only_his_face: bool) -> bool {
    is_only_his(only_his_face, &model())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_raspberry_pi_is_the_robot_unless_the_rehearsal_says_so() {
        for pi in ["Raspberry Pi 5 Model B Rev 1.0\0", "Raspberry Pi 4 Model B Rev 1.5\0"] {
            assert!(is_robot(None, pi) && is_robot(Some(""), pi));
        }
        for other in ["", "ThinkPad X1", "Apple MacBook Air (M2, 2022)\0", "Pine64 Rock64\0"] {
            assert!(!is_robot(None, other) && !is_robot(Some("off"), other), "{other}");
        }
        assert!(is_robot(Some("on"), ""));
    }

    #[test]
    fn only_a_raspberry_pi_that_shows_nothing_but_his_face_may_be_shut_down() {
        let (pi, board) = ("Raspberry Pi 5 Model B Rev 1.0\0", "ThinkPad X1");
        assert!(is_only_his(true, pi));
        assert!(!is_only_his(false, pi) && !is_only_his(true, board) && !is_only_his(true, ""));
    }
}

use crate::layout::{Layout, Switch};
use std::collections::HashMap;

#[derive(Default)]
struct State {
    pressed: bool,
    armed: bool,
    passed: bool,
}

#[derive(Default)]
pub struct Tester {
    keys: HashMap<Switch, State>,
    baseline: bool,
}

impl Tester {
    pub fn new(layout: &Layout) -> Self {
        Self {
            keys: layout
                .keys
                .iter()
                .map(|k| (k.switch, State::default()))
                .collect(),
            baseline: true,
        }
    }

    pub fn sample(&mut self, matrix: &[u32]) {
        self.update(matrix, true);
        self.baseline = false;
    }

    pub fn releases_only(&mut self, matrix: &[u32]) {
        self.update(matrix, false);
    }

    fn update(&mut self, matrix: &[u32], foreground: bool) {
        for (&(row, col), state) in &mut self.keys {
            if !foreground && !state.pressed {
                continue;
            }
            let down = matrix[row] & (1 << col) != 0;
            if state.pressed && !down {
                state.passed |= state.armed;
                state.armed = true;
            } else if self.baseline && !state.pressed {
                // A new key already held on connect or resume needs a fresh press.
                state.armed = !down;
            }
            state.pressed = down;
        }
    }

    pub fn pause(&mut self) {
        // Preserve foreground presses until we see their release, even across focus changes.
        self.baseline = true;
    }

    pub fn reset(&mut self) {
        for state in self.keys.values_mut() {
            state.passed = false;
            state.armed = !state.pressed;
        }
    }

    pub fn status(&self, switch: Switch) -> (bool, bool) {
        let k = &self.keys[&switch];
        (k.pressed, k.passed)
    }

    pub fn progress(&self) -> (usize, usize) {
        (
            self.keys.values().filter(|state| state.passed).count(),
            self.keys.len(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn tester() -> Tester {
        let layout = Layout::parse(
            &json!({"matrix":{"rows":1,"cols":4},
            "layouts":{"keymap":[["0,0","0,2","0,2"]]}}),
            0,
        )
        .unwrap();
        Tester::new(&layout)
    }

    #[test]
    fn chords_and_reset() {
        let mut t = tester();
        t.sample(&[1]);
        t.sample(&[0]);
        assert_eq!(t.progress(), (0, 2));
        t.sample(&[7]);
        assert_eq!(t.status((0, 2)), (true, false));
        t.sample(&[0]);
        assert_eq!(t.progress(), (2, 2));
        t.sample(&[1]);
        t.reset();
        t.sample(&[0]);
        assert_eq!(t.progress(), (0, 2));
    }

    #[test]
    fn release_before_focus_loss_stays_passed() {
        let mut t = tester();
        t.sample(&[0]);
        t.sample(&[1]);
        t.sample(&[0]);
        t.pause();
        t.sample(&[0]);
        assert_eq!(t.status((0, 0)), (false, true));
        assert_eq!(t.progress(), (1, 2));
    }

    #[test]
    fn start_menu_release_counts_without_refocusing() {
        let mut t = tester();
        t.sample(&[0]);
        t.sample(&[1]);
        t.pause();
        assert_eq!(t.status((0, 0)), (true, false));
        t.releases_only(&[5]);
        assert_eq!(t.status((0, 2)), (false, false));
        t.releases_only(&[4]);
        assert_eq!(t.status((0, 0)), (false, true));
        assert_eq!(t.progress(), (1, 2));
        // A background press still held when returning must not pass on release.
        t.sample(&[4]);
        t.sample(&[0]);
        assert_eq!(t.progress(), (1, 2));
    }

    #[test]
    fn resume_reconciles_both_released_and_still_held_keys() {
        let mut t = tester();
        t.sample(&[0]);
        t.sample(&[5]);
        t.pause();
        t.sample(&[1]);
        assert_eq!(t.progress(), (1, 2));
        assert_eq!(t.status((0, 0)), (true, false));
        t.sample(&[0]);
        assert_eq!(t.progress(), (2, 2));
    }

    #[test]
    fn pause_does_not_arm_a_held_key_after_reset() {
        let mut t = tester();
        t.sample(&[0]);
        t.sample(&[5]);
        t.reset();
        t.pause();
        t.releases_only(&[1]);
        t.sample(&[0]);
        assert_eq!(t.progress(), (0, 2));
        t.sample(&[1]);
        t.sample(&[0]);
        assert_eq!(t.progress(), (1, 2));
    }
}

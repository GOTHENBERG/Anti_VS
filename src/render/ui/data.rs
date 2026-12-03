use std::fmt::{Arguments, Write};

use crate::core::time::GameClock;

#[derive(Default)]
pub(super) struct DisplayText<K> {
    key: Option<K>,
    text: String,
}

impl<K: PartialEq> DisplayText<K> {
    pub(super) fn get(&mut self, key: K, args: Arguments<'_>) -> &str {
        if self.key.as_ref() != Some(&key) {
            self.text.clear();
            self.text.write_fmt(args).expect("writing to a String");
            self.key = Some(key);
        }
        &self.text
    }
}

// Rust's decimal formatter rounds halfway cases to even and preserves signed zero.
pub(super) fn rounded_key(value: f32, scale: f64) -> u64 {
    (f64::from(value) * scale).round_ties_even().to_bits()
}

#[derive(Default)]
pub(super) struct HudClock(DisplayText<u32>);

impl HudClock {
    pub(super) fn remaining(&mut self, clock: &GameClock) -> &str {
        self.label(clock.remaining_display_seconds())
    }

    pub(super) fn elapsed(&mut self, clock: &GameClock) -> &str {
        self.label(clock.elapsed_display_seconds())
    }

    fn label(&mut self, seconds: u32) -> &str {
        self.0.get(seconds, format_args!("{:02}:{:02}", seconds / 60, seconds % 60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_label_refreshes_only_at_the_displayed_precision() {
        let mut label = DisplayText::default();
        assert_eq!(label.get(rounded_key(2.125, 10.0), format_args!("{:.1}", 2.125)), "2.1");
        assert_eq!(label.get(rounded_key(2.14, 10.0), format_args!("unexpected refresh")), "2.1");
        assert_eq!(label.get(rounded_key(2.25, 10.0), format_args!("{:.1}", 2.25)), "2.2");
        assert_ne!(rounded_key(-0.0, 1.0), rounded_key(0.0, 1.0));
    }

    #[test]
    fn clock_can_cross_a_minute_and_rewind_on_restart() {
        let mut clock = HudClock::default();
        for (seconds, expected) in [(0, "00:00"), (59, "00:59"), (60, "01:00"), (60, "01:00"), (0, "00:00")] {
            assert_eq!(clock.label(seconds), expected);
        }
    }
}

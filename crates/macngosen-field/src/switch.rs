//! Option and Shift tapped together, one of the keys that switch between Vietnamese and English.

/// Held longer than this, the chord was not meant as a switch.
const MAX_MS: u64 = 1000;

#[derive(Default, Debug)]
pub struct SwitchTap {
    /// When both went down, and how many keys and clicks there had been.
    both: Option<(u64, u64)>,
    /// The chord completed or was spoiled: nothing counts until every modifier is up.
    done: bool,
}

impl SwitchTap {
    /// Takes the modifiers held now; `other` is Control or Command. `inputs` counts every key
    /// press, click and scroll of the session, also those that never reach an input method.
    /// True when this release completes the tap.
    pub fn changed(&mut self, option: bool, shift: bool, other: bool, inputs: u64, now_ms: u64) -> bool {
        if !option && !shift && !other {
            let tapped = self.complete(inputs, now_ms);
            *self = Self::default();
            return tapped;
        }
        if other {
            self.done = true;
        }
        if option && shift {
            if !self.done && self.both.is_none() {
                self.both = Some((now_ms, inputs));
            }
            return false;
        }
        // The first of the two went up.
        if self.both.is_some() {
            let tapped = self.complete(inputs, now_ms);
            self.done = true;
            return tapped;
        }
        false
    }

    fn complete(&self, inputs: u64, now_ms: u64) -> bool {
        !self.done && self.both.is_some_and(|(at, seen)| seen == inputs && now_ms.saturating_sub(at) <= MAX_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::SwitchTap;

    /// Each step: option, shift, other, inputs, ms. Returns how often it switched.
    fn switches(steps: &[(bool, bool, bool, u64, u64)]) -> usize {
        let mut tap = SwitchTap::default();
        steps.iter().filter(|s| tap.changed(s.0, s.1, s.2, s.3, s.4)).count()
    }

    #[test]
    fn a_tap_switches_once_in_either_order() {
        assert_eq!(switches(&[(true, false, false, 5, 0), (true, true, false, 5, 40), (true, false, false, 5, 90), (false, false, false, 5, 120)]), 1);
        assert_eq!(switches(&[(false, true, false, 5, 0), (true, true, false, 5, 40), (true, false, false, 5, 90), (false, false, false, 5, 120)]), 1);
        assert_eq!(switches(&[(true, true, false, 5, 0), (false, false, false, 5, 90)]), 1);
    }

    #[test]
    fn a_key_or_a_click_in_between_makes_it_a_shortcut() {
        assert_eq!(switches(&[(true, true, false, 5, 0), (true, false, false, 6, 90), (false, false, false, 6, 120)]), 0);
    }

    #[test]
    fn a_third_modifier_or_a_long_hold_is_no_tap() {
        assert_eq!(switches(&[(true, true, false, 5, 0), (true, true, true, 5, 30), (true, true, false, 5, 60), (false, false, false, 5, 90)]), 0);
        assert_eq!(switches(&[(false, false, true, 5, 0), (true, true, true, 5, 30), (true, true, false, 5, 60), (true, false, false, 5, 90)]), 0);
        assert_eq!(switches(&[(true, true, false, 5, 0), (true, false, false, 5, 1001)]), 0);
    }

    #[test]
    fn one_modifier_alone_never_switches() {
        assert_eq!(switches(&[(true, false, false, 5, 0), (false, false, false, 5, 50), (false, true, false, 5, 80), (false, false, false, 5, 120)]), 0);
    }

    #[test]
    fn a_second_tap_needs_every_modifier_up() {
        let up = (false, false, false, 5, 200);
        assert_eq!(switches(&[(true, true, false, 5, 0), (true, false, false, 5, 50), (true, true, false, 5, 90), (true, false, false, 5, 130), up]), 1);
        assert_eq!(switches(&[(true, true, false, 5, 0), up, (true, true, false, 5, 300), (false, true, false, 5, 350), up]), 2);
    }
}

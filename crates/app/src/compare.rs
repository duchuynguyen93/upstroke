//! The two sides of an A/B compare: which sound sits where, which one is in use, and which still
//! need their bank built. `B` is the bank, so the rules can be tested without building any.

use upstroke_sound::Sound;

use crate::settings::Selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

#[derive(Debug)]
pub struct Slot<B> {
    pub selection: Selection,
    /// The sound with the changes made to it.
    pub sound: Sound,
    /// The bank of `sound`, and its sample rate.
    bank: Option<(B, u32)>,
    /// Rate at which `sound` could not be built.
    failed: Option<u32>,
}

impl<B> Slot<B> {
    fn new(selection: Selection, sound: Sound, bank: Option<(B, u32)>) -> Self {
        Self {
            selection,
            sound,
            bank,
            failed: None,
        }
    }

    fn lacks(&self, rate: u32) -> bool {
        self.bank.as_ref().is_none_or(|b| b.1 != rate) && self.failed != Some(rate)
    }
}

#[derive(Debug)]
pub struct Compare<B> {
    a: Slot<B>,
    b: Option<Slot<B>>,
    active: Side,
    /// Change sides between phrases of the listen test.
    pub alternate: bool,
}

impl<B: Clone> Compare<B> {
    pub fn new(selection: Selection, sound: Sound, bank: Option<(B, u32)>) -> Self {
        Self {
            a: Slot::new(selection, sound, bank),
            b: None,
            active: Side::A,
            alternate: true,
        }
    }

    pub fn active(&self) -> Side {
        self.active
    }

    pub fn slot(&self, side: Side) -> Option<&Slot<B>> {
        match side {
            Side::A => Some(&self.a),
            Side::B => self.b.as_ref(),
        }
    }

    fn active_mut(&mut self) -> &mut Slot<B> {
        match (&mut self.b, self.active) {
            (Some(b), Side::B) => b,
            _ => &mut self.a,
        }
    }

    pub fn uses(&self, selection: &Selection) -> bool {
        self.a.selection == *selection || self.b.as_ref().is_some_and(|b| b.selection == *selection)
    }

    /// Make a side the one in use; false when it is empty.
    pub fn switch(&mut self, side: Side) -> bool {
        let there = self.slot(side).is_some();
        if there {
            self.active = side;
        }
        there
    }

    /// A sound picked in a list: a side that already has it keeps its changes, else it goes to B.
    pub fn pick(&mut self, selection: Selection, sound: Sound) {
        if self.a.selection == selection {
            self.active = Side::A;
            return;
        }
        if self.b.as_ref().is_none_or(|b| b.selection != selection) {
            self.b = Some(Slot::new(selection, sound, None));
        }
        self.active = Side::B;
    }

    /// The sound in use was changed: keep the change and stay on this side.
    pub fn edit(&mut self, sound: Sound) {
        self.alternate = false;
        let slot = self.active_mut();
        slot.sound = sound;
        slot.bank = None;
        slot.failed = None;
    }

    /// The sound in use was saved under a new entry.
    pub fn saved_as(&mut self, selection: Selection) {
        self.active_mut().selection = selection;
    }

    /// A build of `sound` finished (`None`: it failed). Late ones still fill their side.
    pub fn built(&mut self, sound: &Sound, rate: u32, bank: Option<B>) {
        for slot in std::iter::once(&mut self.a).chain(&mut self.b) {
            if slot.sound != *sound {
                continue;
            }
            match &bank {
                Some(bank) => slot.bank = Some((bank.clone(), rate)),
                None => slot.failed = Some(rate),
            }
        }
    }

    pub fn bank(&self, side: Side, rate: u32) -> Option<B> {
        let (bank, at) = self.slot(side)?.bank.as_ref()?;
        (*at == rate).then(|| bank.clone())
    }

    /// Both sides can be switched to without a build.
    pub fn ready(&self, rate: u32) -> bool {
        self.bank(Side::A, rate).is_some() && self.bank(Side::B, rate).is_some()
    }

    /// The next side that needs a bank at `rate`, the one in use first.
    pub fn missing(&self, rate: u32) -> Option<(&Selection, &Sound)> {
        [self.active, self.active.other()]
            .into_iter()
            .filter_map(|side| self.slot(side))
            .find(|s| s.lacks(rate))
            .map(|s| (&s.selection, &s.sound))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn id(name: &str) -> Selection {
        Selection::Builtin(name.to_owned())
    }

    /// A sound that differs from the others by its pitch.
    fn sound(pitch: f32) -> Sound {
        let mut s = Sound::default();
        s.mix.pitch = pitch;
        s
    }

    fn started() -> Compare<u8> {
        Compare::new(id("a"), sound(1.0), Some((1, RATE)))
    }

    #[test]
    fn picking_fills_b_and_picking_a_again_only_switches() {
        let mut c = started();
        assert_eq!(c.active(), Side::A);
        assert!(!c.switch(Side::B) && !c.ready(RATE));
        c.pick(id("b"), sound(2.0));
        assert_eq!(c.active(), Side::B);
        assert_eq!(c.missing(RATE), Some((&id("b"), &sound(2.0))));
        c.built(&sound(2.0), RATE, Some(2));
        assert!(c.ready(RATE));
        c.pick(id("a"), sound(9.0));
        assert_eq!(c.active(), Side::A);
        // A keeps its own sound, not the one of the list.
        assert_eq!(c.slot(Side::A).map(|s| &s.sound), Some(&sound(1.0)));
        assert_eq!(c.bank(Side::A, RATE), Some(1));
        // Another pick replaces B.
        c.pick(id("c"), sound(3.0));
        assert!(c.uses(&id("c")) && !c.uses(&id("b")));
        assert_eq!(c.bank(Side::B, RATE), None);
    }

    #[test]
    fn switching_keeps_both_banks() {
        let mut c = started();
        c.pick(id("b"), sound(2.0));
        c.built(&sound(2.0), RATE, Some(2));
        for (side, bank) in [(Side::A, 1), (Side::B, 2), (Side::A, 1)] {
            assert!(c.switch(side));
            assert_eq!((c.active(), c.bank(side, RATE)), (side, Some(bank)));
            assert_eq!(c.missing(RATE), None);
        }
        assert!(c.alternate);
    }

    #[test]
    fn an_edit_goes_to_the_side_in_use_and_stops_alternating() {
        let mut c = started();
        c.pick(id("b"), sound(2.0));
        c.built(&sound(2.0), RATE, Some(2));
        c.edit(sound(2.5));
        assert!(!c.alternate);
        assert_eq!(c.bank(Side::B, RATE), None);
        assert_eq!(c.bank(Side::A, RATE), Some(1));
        assert_eq!(c.missing(RATE), Some((&id("b"), &sound(2.5))));
        c.switch(Side::A);
        c.switch(Side::B);
        assert_eq!(c.slot(Side::B).map(|s| &s.sound), Some(&sound(2.5)));
        c.saved_as(Selection::Custom(1));
        assert!(c.uses(&Selection::Custom(1)) && c.uses(&id("a")));
    }

    #[test]
    fn a_late_build_only_fills_its_own_side() {
        let mut c = started();
        c.pick(id("b"), sound(2.0));
        // Back on A before B was built.
        c.switch(Side::A);
        c.built(&sound(2.0), RATE, Some(2));
        assert_eq!(c.active(), Side::A);
        assert_eq!(c.bank(Side::A, RATE), Some(1));
        assert_eq!(c.bank(Side::B, RATE), Some(2));
        // A sound that no side holds any more changes nothing.
        c.built(&sound(7.0), RATE, Some(7));
        assert_eq!(c.bank(Side::B, RATE), Some(2));
    }

    #[test]
    fn a_new_rate_rebuilds_both_sides_the_one_in_use_first() {
        let mut c = started();
        c.pick(id("b"), sound(2.0));
        c.built(&sound(2.0), RATE, Some(2));
        assert!(!c.ready(44_100));
        assert_eq!(c.missing(44_100).map(|m| m.0), Some(&id("b")));
        c.built(&sound(2.0), 44_100, Some(3));
        assert_eq!(c.missing(44_100).map(|m| m.0), Some(&id("a")));
        c.built(&sound(1.0), 44_100, Some(4));
        assert!(c.ready(44_100));
        assert_eq!(c.missing(44_100), None);
    }

    #[test]
    fn a_failed_build_is_not_asked_for_again() {
        let mut c = started();
        c.pick(id("b"), sound(2.0));
        c.built(&sound(2.0), RATE, None);
        assert_eq!(c.missing(RATE), None);
        assert!(!c.ready(RATE));
    }
}

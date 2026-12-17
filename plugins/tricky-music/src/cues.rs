//! When SSX Tricky plays the samples of `tricky.bnk`, as its code does it.
//!
//! In SSX Tricky (SLUS-20326) the rider is "Tricky" while the boost meter
//! is full: `AddBoost` (0x11b018) sets the Tricky timer (rider +0x24) to
//! 20 s whenever boost is added at a full meter, and tells the audio system
//! (0x21dce0). That call first runs the check below, then remembers the
//! rider and the number of letters (rider +0x58a8), and arms three cues.
//! Every audio frame (0x21c6d0), in this order and at most one a frame:
//!
//! - letter: the rider has more letters than at the arming: sample 0, and
//!   nothing stays armed;
//! - end: the timer is at or below 0: sample 2, and nothing stays armed;
//! - warn: the timer is below 2.7 s: sample 1, once.
//!
//! When the Tricky time starts (the timer was at or below 0 before the
//! boost) the song's loop starts too (0x21c610): the last of the first
//! `PhrasesPerBank` phrases of its loop bank (`LOOPDATA` in `MUSIC.INF`),
//! one slice a beat from the song's next beat on (0x225878, 0x2246a8),
//! at the song's `AsyncLevel` and the uber level. The phrase is played
//! twice, then the loop ends (0x20df08; it goes on only while a flag of the
//! big-air effect is set, which is not rebuilt here). It also ends when
//! the timer runs out and when the letter or the warn sample starts.
//!
//! End and warn are armed only below six letters (with TRICKY spelled the
//! timer no longer counts). Samples 0 and 2 cut off a sample 1 that still
//! plays. The samples come from sound bank 5 (`TRICKY` in `BANKS.INF`) at
//! the "uber" level (`UBERLEVEL = 85` in `AUDIO.INF`).
//!
//! SSX 3 kept the mechanism: `Rider_AddBoost` (0x10e098) starts the Uber
//! time the same way, with `uberTimer` (+0x2f0, 20 s) for the Tricky timer
//! and `uberLevel` (+0x2f4: 1 when Uber time starts, one more with each
//! Uber trick, 10 = SUPER UBER spelled) for the letters.

/// Below this many seconds of Tricky time the warn sample plays.
pub const WARN_BELOW: f32 = 2.7;
/// The level in `AUDIO.INF` (`UBERLEVEL = 85`), of 100.
pub const LEVEL: f32 = 0.85;

/// The samples of the bank, by what sets them off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Letter,
    Warn,
    End,
}

impl Cue {
    /// The patch of `tricky.bnk`.
    pub fn patch(self) -> usize {
        match self {
            Cue::Letter => 0,
            Cue::Warn => 1,
            Cue::End => 2,
        }
    }

    /// Does it cut off a warn sample that still plays?
    pub fn cuts_warn(self) -> bool {
        self != Cue::Warn
    }

    /// Does it end the loop? (The end sample comes with the timer at 0,
    /// which has ended the loop already.)
    pub fn ends_loop(self) -> bool {
        self != Cue::End
    }
}

/// What is armed, and for which rider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cues {
    rider: u32,
    level: i32,
    letter: bool,
    end: bool,
    warn: bool,
}

impl Cues {
    /// The rider to look at on the next frame.
    pub fn rider(&self) -> Option<u32> {
        (self.rider != 0).then_some(self.rider)
    }

    pub fn clear(&mut self) {
        *self = Cues::default();
    }

    /// One audio frame, with the armed rider's level and timer.
    pub fn tick(&mut self, level: i32, timer: f32) -> Option<Cue> {
        if self.rider == 0 {
            return None;
        }
        if self.letter && self.level < level {
            self.clear();
            return Some(Cue::Letter);
        }
        if self.end && timer <= 0.0 {
            self.clear();
            return Some(Cue::End);
        }
        if self.warn && timer < WARN_BELOW {
            self.warn = false;
            return Some(Cue::Warn);
        }
        None
    }

    /// Boost was added to `rider` at a full meter (after a [`tick`](Self::tick)).
    /// `complete`: the level at which the timer no longer counts.
    pub fn arm(&mut self, rider: u32, level: i32, complete: i32) {
        // The original only ever sets the two timed flags here.
        let timed = level < complete;
        *self = Cues { rider, level, letter: true, end: self.end || timed, warn: self.warn || timed };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: u32 = 0x0100_0000;

    #[test]
    fn nothing_plays_before_the_meter_was_full() {
        let mut c = Cues::default();
        assert_eq!(c.rider(), None);
        assert_eq!(c.tick(3, 0.0), None);
    }

    #[test]
    fn the_time_running_out_warns_once_and_ends_once() {
        let mut c = Cues::default();
        c.arm(R, 1, 10);
        assert_eq!(c.rider(), Some(R));
        assert_eq!(c.tick(1, 20.0), None);
        assert_eq!(c.tick(1, 2.7), None, "not yet at 2.7 s");
        assert_eq!(c.tick(1, 2.69), Some(Cue::Warn));
        assert_eq!(c.tick(1, 1.0), None, "once");
        assert_eq!(c.tick(1, 0.0), Some(Cue::End));
        assert_eq!(c.rider(), None, "nothing stays armed");
        assert_eq!(c.tick(1, -1.0), None);
    }

    #[test]
    fn an_uber_trick_plays_the_letter_sample_and_disarms_the_rest() {
        let mut c = Cues::default();
        c.arm(R, 1, 10);
        assert_eq!(c.tick(2, 15.0), Some(Cue::Letter));
        // Until boost is added again nothing is armed: no warn, no end.
        assert_eq!(c.tick(2, 2.0), None);
        assert_eq!(c.tick(2, 0.0), None);
    }

    #[test]
    fn the_letter_comes_before_the_end_on_the_same_frame() {
        let mut c = Cues::default();
        c.arm(R, 1, 10);
        assert_eq!(c.tick(2, 0.0), Some(Cue::Letter));
        assert_eq!(c.tick(2, 0.0), None);
    }

    #[test]
    fn more_boost_at_a_full_meter_arms_again_with_the_new_level() {
        let mut c = Cues::default();
        c.arm(R, 1, 10);
        assert_eq!(c.tick(1, 2.0), Some(Cue::Warn));
        // The original sets the warn flag again on every arming.
        c.arm(R, 1, 10);
        assert_eq!(c.tick(1, 2.0), Some(Cue::Warn));
        c.arm(R, 4, 10);
        assert_eq!(c.tick(4, 20.0), None, "the level it was armed with is not a new letter");
        assert_eq!(c.tick(5, 20.0), Some(Cue::Letter));
    }

    #[test]
    fn with_the_word_spelled_the_timer_sets_nothing_off() {
        let mut c = Cues::default();
        c.arm(R, 10, 10);
        assert_eq!(c.tick(10, 1.0), None);
        assert_eq!(c.tick(10, 0.0), None);
        assert_eq!(c.rider(), Some(R), "the letter cue stays armed");
    }

    #[test]
    fn the_samples_are_the_bank_s_three_patches() {
        assert_eq!([Cue::Letter.patch(), Cue::Warn.patch(), Cue::End.patch()], [0, 1, 2]);
        assert!(Cue::Letter.cuts_warn() && Cue::End.cuts_warn() && !Cue::Warn.cuts_warn());
        assert!(Cue::Letter.ends_loop() && Cue::Warn.ends_loop() && !Cue::End.ends_loop());
    }
}

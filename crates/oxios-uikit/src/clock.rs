//! The time an app is shown: the display's, without what passed while the app was away.

use std::time::Duration;

/// Turns the times of the display, in seconds since the phone started, into the app's.
///
/// Away is a pause. An app whose pictures move with the time goes on where it was, and does not run through what it
/// has missed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// What to take off: when the app began, and all the time it was away.
    lost: f64,
    /// Since when it is away.
    away: Option<f64>,
    /// The last frame's time.
    last: Option<f64>,
}

impl Clock {
    /// The clock of an app that begins at `now`.
    pub fn new(now: f64) -> Clock {
        Clock {
            lost: now,
            away: None,
            last: None,
        }
    }

    /// The app is sent away.
    pub fn leave(&mut self, now: f64) {
        self.away.get_or_insert(now);
    }

    /// It is brought back.
    pub fn back(&mut self, now: f64) {
        if let Some(since) = self.away.take() {
            self.lost += (now - since).max(0.0);
        }
    }

    /// The app's time at `time`.
    pub fn at(&self, time: f64) -> Duration {
        let time = self.away.map_or(time, |since| time.min(since));
        Duration::try_from_secs_f64(time - self.lost).unwrap_or_default()
    }

    /// The time of the frame that is on the display at `time`, or nothing if there was one of that time, or a later
    /// one: right after coming back the display may still count from before.
    pub fn frame(&mut self, time: f64) -> Option<Duration> {
        let time = time - self.lost;
        if self.away.is_some() || time < 0.0 || self.last.is_some_and(|last| time <= last) {
            return None;
        }
        self.last = Some(time);
        Duration::try_from_secs_f64(time).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::Clock;
    use std::time::Duration;

    #[test]
    fn away_is_a_pause() {
        let mut clock = Clock::new(100.0);
        assert_eq!(clock.frame(100.5), Some(Duration::from_millis(500)));
        clock.leave(101.0);
        assert_eq!(clock.at(105.0), Duration::from_secs(1));
        assert_eq!(clock.frame(105.0), None);
        clock.back(110.0);
        assert_eq!(clock.at(110.0), Duration::from_secs(1));
        assert_eq!(clock.frame(110.25), Some(Duration::from_millis(1250)));
    }

    #[test]
    fn no_time_is_given_twice() {
        let mut clock = Clock::new(0.0);
        assert!(clock.frame(1.0).is_some());
        assert!(clock.frame(1.0).is_none());
        clock.leave(1.0);
        clock.back(9.0);
        // The display's time of before the return.
        assert!(clock.frame(8.5).is_none());
        assert!(clock.frame(9.0).is_none());
        assert!(clock.frame(9.25).is_some());
    }

    #[test]
    fn being_sent_away_twice_counts_from_the_first() {
        let mut clock = Clock::new(0.0);
        clock.leave(1.0);
        clock.leave(2.0);
        clock.back(3.0);
        clock.back(4.0);
        assert_eq!(clock.at(4.0), Duration::from_secs(2));
    }
}

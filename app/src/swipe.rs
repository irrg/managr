//! Two-finger swipes on the space icons switch spaces: left or up for the
//! next, right or down for the previous (as content moves with natural
//! scrolling).
//!
//! A trackpad sends a swipe as scroll events with phases. One gesture
//! switches at most one space, once it has gone far enough, mostly in one
//! direction. Momentum after the fingers lift belongs to the same gesture.

/// How far, in points, before a swipe counts.
const DISTANCE: f32 = 60.;

#[derive(Default)]
pub struct Swipe {
    dx: f32,
    dy: f32,
    /// This gesture already switched.
    done: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
}

impl Swipe {
    /// Feeds one scroll step. Returns +1 for the next space, -1 for the
    /// previous, once per gesture.
    pub fn feed(&mut self, dx: f32, dy: f32, phase: Phase) -> Option<i32> {
        if phase == Phase::Started {
            *self = Swipe::default();
        }
        if self.done {
            return None;
        }
        self.dx += dx;
        self.dy += dy;
        // The way it mostly goes, once far enough; a diagonal counts for
        // neither.
        let along = if self.dx.abs() >= self.dy.abs() * 2. {
            self.dx
        } else if self.dy.abs() >= self.dx.abs() * 2. {
            self.dy
        } else {
            return None;
        };
        if along.abs() < DISTANCE {
            return None;
        }
        self.done = true;
        // Fingers moving left (or up) move content that way (negative): the
        // next space comes in from the right (or below).
        Some(if along < 0. { 1 } else { -1 })
    }
}

/// The space to switch to, staying within `0..count`.
pub fn target(active: usize, step: i32, count: usize) -> Option<usize> {
    let next = active as i64 + step as i64;
    (next >= 0 && (next as usize) < count && next as usize != active).then_some(next as usize)
}

/// The first item to show in a row that fits `fit`, so `active` is in view:
/// unchanged if it already is, else moved just enough.
pub fn visible_from(first: usize, active: usize, fit: usize) -> usize {
    let fit = fit.max(1);
    if active < first {
        active
    } else if active >= first + fit {
        active + 1 - fit
    } else {
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_left_swipe_goes_to_the_next_space_once() {
        let mut s = Swipe::default();
        assert_eq!(s.feed(-20., 0., Phase::Started), None);
        assert_eq!(s.feed(-30., 2., Phase::Moved), None);
        assert_eq!(s.feed(-30., 0., Phase::Moved), Some(1));
        // The rest of the gesture, momentum included, does nothing more.
        assert_eq!(s.feed(-200., 0., Phase::Moved), None);
        assert_eq!(s.feed(-50., 0., Phase::Ended), None);
        assert_eq!(s.feed(-80., 0., Phase::Moved), None);
    }

    #[test]
    fn a_right_swipe_goes_back() {
        let mut s = Swipe::default();
        s.feed(10., 0., Phase::Started);
        assert_eq!(s.feed(70., 0., Phase::Moved), Some(-1));
    }

    #[test]
    fn up_is_next_and_down_is_previous() {
        let mut s = Swipe::default();
        s.feed(0., -30., Phase::Started);
        assert_eq!(s.feed(0., -40., Phase::Moved), Some(1));
        let mut s = Swipe::default();
        s.feed(0., 30., Phase::Started);
        assert_eq!(s.feed(0., 40., Phase::Moved), Some(-1));
    }

    #[test]
    fn diagonals_do_nothing() {
        let mut s = Swipe::default();
        s.feed(-50., -50., Phase::Started);
        assert_eq!(s.feed(-50., -50., Phase::Moved), None);
    }

    #[test]
    fn the_row_slides_only_as_far_as_it_must() {
        // Four fit: the first four need no sliding.
        assert_eq!(visible_from(0, 3, 4), 0);
        // The fifth: slide by one; back to the first: slide all the way.
        assert_eq!(visible_from(0, 4, 4), 1);
        assert_eq!(visible_from(1, 2, 4), 1);
        assert_eq!(visible_from(2, 0, 4), 0);
    }

    #[test]
    fn spaces_stop_at_the_ends() {
        assert_eq!(target(0, 1, 4), Some(1));
        assert_eq!(target(3, 1, 4), None);
        assert_eq!(target(0, -1, 4), None);
        assert_eq!(target(2, -1, 4), Some(1));
    }
}

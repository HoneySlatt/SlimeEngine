//! When a swap chain's images showed, from DXGI's statistics
//! (`docs/adr/0341-windows-images-times-from-dxgis-statistics-borrowed-from-wgpu-just-in-time-asked-until-measured.md`):
//! part of the host's core, which calls no platform, each reading given to it by `crate::gpu`, so
//! that it is tested on every platform.
//!
//! DXGI numbers a swap chain's presents, and tells of the last image shown its present's number and
//! the refresh that showed it, counted; and of the refresh last timed, its count and its time. The
//! two refreshes are often the same one; where they part, the image's time lies on the line that
//! two refreshes timed draw. An image that a later one follows between two readings is not told.
//!
//! What cannot be true is not told either: a time of zero, which Windows Server 2025 gives on a
//! display without a graphics card; an image shown before its present ended; two refreshes timed
//! that no display's period parts.

use std::collections::VecDeque;

use uwui::time::Instant;

use crate::pacing::GAP_RANGE;

/// How many presents wait for their image's time at most: the oldest is let go of past it.
const WAITING: usize = 16;

/// What DXGI tells at once (`DXGI_FRAME_STATISTICS`), its time on the host's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    /// The number of the last present whose image showed.
    pub(crate) present: u32,
    /// The refresh that showed it, counted.
    pub(crate) refresh: u32,
    /// The refresh last timed: its count, and its time.
    pub(crate) timed: (u32, Instant),
}

/// The presents of one swap chain whose images' times are awaited: a swap chain made again starts
/// another, its presents numbered anew.
#[derive(Debug, Default)]
pub(crate) struct Statistics {
    /// The presents not told yet, oldest first.
    waiting: VecDeque<Present>,
    /// The last two refreshes timed, of different counts, the older first.
    timed: Option<(u32, Instant)>,
    before: Option<(u32, Instant)>,
}

/// A present whose image's time is awaited.
#[derive(Clone, Copy, Debug)]
struct Present {
    /// Its number, as DXGI counts them.
    number: u32,
    /// The host's number of its image.
    image: u64,
    /// When it ended.
    ended: Instant,
}

impl Statistics {
    /// The host presented the image that it numbers `image`, DXGI's present numbered `number`, which
    /// ended at `ended`.
    pub(crate) fn presented(&mut self, number: u32, image: u64, ended: Instant) {
        if self.waiting.len() == WAITING {
            self.waiting.pop_front();
        }
        self.waiting.push_back(Present {
            number,
            image,
            ended,
        });
    }

    /// The image that `reading` tells shown, by the host's number, and when; none where it was told
    /// already, or where its time is not known. The presents before it are let go of.
    pub(crate) fn told(&mut self, reading: Reading) -> Option<(u64, Instant)> {
        if reading.timed.1 == Instant::from_nanos(0) {
            return None;
        }
        if self.timed.is_none_or(|timed| timed.0 != reading.timed.0) {
            self.before = self.timed.replace(reading.timed);
        }
        let at = self
            .waiting
            .iter()
            .position(|present| present.number == reading.present)?;
        let present = self.waiting.drain(..=at).next_back()?;
        let shown = self.time_of(reading.refresh)?;
        (shown >= present.ended).then_some((present.image, shown))
    }

    /// When the refresh counted `refresh` came: the last timed, or on the line that the last two
    /// timed draw.
    fn time_of(&self, refresh: u32) -> Option<Instant> {
        let (count, at) = self.timed?;
        // The counts wrap: their distance is what is told.
        let after = i64::from(refresh.wrapping_sub(count).cast_signed());
        if after == 0 {
            return Some(at);
        }
        let (count_before, before) = self.before?;
        let refreshes = count.wrapping_sub(count_before);
        let period = at.saturating_duration_since(before) / refreshes.max(1);
        if !(GAP_RANGE.0..=GAP_RANGE.1).contains(&period) {
            return None;
        }
        let gap = i128::from(at.as_nanos()) - i128::from(before.as_nanos());
        let nanos =
            i128::from(at.as_nanos()) + gap * i128::from(after) / i128::from(refreshes.max(1));
        u64::try_from(nanos).ok().map(Instant::from_nanos)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn at(micros: u64) -> Instant {
        Instant::from_nanos(micros * 1_000)
    }

    /// The time of the tests' refresh counted `count`: one every 4 ms.
    fn refresh(count: u32) -> Instant {
        at(u64::from(count) * 4_000)
    }

    fn reading(present: u32, shown: u32, timed: u32) -> Reading {
        Reading {
            present,
            refresh: shown,
            timed: (timed, refresh(timed)),
        }
    }

    /// Presents numbered from 1, their images from 0, each ended 1 ms after the refresh of its
    /// image's number plus 100.
    fn presented(count: u32) -> Statistics {
        let mut statistics = Statistics::default();
        for image in 0..count {
            let ended = refresh(100 + image) + Duration::from_millis(1);
            statistics.presented(image + 1, u64::from(image), ended);
        }
        statistics
    }

    #[test]
    fn an_image_is_told_once_by_its_present_at_the_refresh_that_showed_it() {
        let mut statistics = presented(3);
        assert_eq!(
            statistics.told(reading(1, 102, 102)),
            Some((0, refresh(102)))
        );
        assert_eq!(statistics.told(reading(1, 102, 102)), None);
        // The second is let go of, its image followed by the third's before a reading told it.
        assert_eq!(
            statistics.told(reading(3, 104, 104)),
            Some((2, refresh(104)))
        );
        assert_eq!(statistics.told(reading(2, 103, 104)), None);
        assert!(statistics.waiting.is_empty());
    }

    #[test]
    fn a_refresh_other_than_the_one_timed_lies_on_the_line_of_two_timed() {
        let mut statistics = presented(3);
        // One refresh timed says nothing of another.
        assert_eq!(statistics.told(reading(1, 102, 103)), None);
        assert_eq!(
            statistics.told(reading(2, 103, 105)),
            Some((1, refresh(103)))
        );
        // After a rest of a million refreshes, the line is as exact.
        assert_eq!(
            statistics.told(reading(3, 104, 1_000_105)),
            Some((2, refresh(104)))
        );
    }

    #[test]
    fn counts_that_wrap_keep_their_distance() {
        let mut statistics = Statistics::default();
        statistics.presented(u32::MAX, 7, at(1_000));
        statistics.presented(0, 8, at(5_000));
        let timed = |count, micros| (count, at(micros));
        assert_eq!(
            statistics.told(Reading {
                present: u32::MAX,
                refresh: u32::MAX - 1,
                timed: timed(u32::MAX - 1, 4_000),
            }),
            Some((7, at(4_000)))
        );
        assert_eq!(
            statistics.told(Reading {
                present: 0,
                refresh: u32::MAX,
                timed: timed(1, 16_000),
            }),
            Some((8, at(8_000)))
        );
    }

    #[test]
    fn what_cannot_be_true_is_not_told() {
        // The counts alone, their times left at zero, as on Windows Server 2025 without a card.
        let mut statistics = presented(2);
        let zero = Reading {
            present: 1,
            refresh: 0,
            timed: (0, at(0)),
        };
        assert_eq!(statistics.told(zero), None);
        // Nor does it draw a line: one refresh timed after it says nothing of another.
        assert_eq!(statistics.told(reading(2, 103, 105)), None);
        let mut statistics = presented(2);
        // An image shown before its present ended.
        assert_eq!(statistics.told(reading(1, 99, 99)), None);
        // Two refreshes a second apart, of counts that follow each other: no display's period.
        let mut statistics = presented(2);
        assert_eq!(
            statistics.told(reading(1, 102, 102)),
            Some((0, refresh(102)))
        );
        let far = Reading {
            present: 2,
            refresh: 104,
            timed: (103, refresh(102) + Duration::from_secs(1)),
        };
        assert_eq!(statistics.told(far), None);
        // Counts that go back, as after another program filled the display.
        assert_eq!(statistics.told(reading(2, 5, 4)), None);
    }

    #[test]
    fn presents_never_told_are_let_go_of() {
        let mut statistics = presented(40);
        assert_eq!(statistics.waiting.len(), WAITING);
        assert_eq!(statistics.told(reading(1, 102, 102)), None);
        assert_eq!(
            statistics.told(reading(40, 141, 141)),
            Some((39, refresh(141)))
        );
    }
}

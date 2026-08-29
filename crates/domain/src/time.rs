use crate::DomainError;
use serde::{Deserialize, Deserializer, Serialize};

pub const MAX_SAFE_FRAME: u64 = 9_007_199_254_740_991;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct FramePosition(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct FrameCount(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameRange {
    start: FramePosition,
    end: FramePosition,
}

impl FramePosition {
    pub fn new(value: u64) -> Result<Self, DomainError> {
        if value <= MAX_SAFE_FRAME {
            Ok(Self(value))
        } else {
            Err(DomainError::FrameValueOutOfRange { value })
        }
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, count: FrameCount) -> Result<Self, DomainError> {
        let end = self
            .0
            .checked_add(count.get())
            .ok_or(DomainError::FrameOverflow {
                start_frame: self.0,
                frame_count: count.get(),
            })?;
        if end <= MAX_SAFE_FRAME {
            Ok(Self(end))
        } else {
            Err(DomainError::FrameOverflow {
                start_frame: self.0,
                frame_count: count.get(),
            })
        }
    }
}

impl FrameCount {
    pub fn new(value: u64) -> Result<Self, DomainError> {
        if value <= MAX_SAFE_FRAME {
            Ok(Self(value))
        } else {
            Err(DomainError::FrameValueOutOfRange { value })
        }
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl<'de> Deserialize<'de> for FramePosition {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(u64::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for FrameCount {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(u64::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl FrameRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, DomainError> {
        let start = FramePosition::new(start_frame)?;
        let end = FramePosition::new(end_frame)?;
        if end <= start {
            return Err(DomainError::EmptyFrameRange {
                start_frame,
                end_frame,
            });
        }
        Ok(Self { start, end })
    }

    pub fn from_start_and_count(
        start: FramePosition,
        count: FrameCount,
    ) -> Result<Self, DomainError> {
        if count.is_empty() {
            return Err(DomainError::EmptyFrameRange {
                start_frame: start.get(),
                end_frame: start.get(),
            });
        }
        let end = start.checked_add(count)?;
        Ok(Self { start, end })
    }

    #[must_use]
    pub const fn start(self) -> FramePosition {
        self.start
    }

    #[must_use]
    pub const fn end(self) -> FramePosition {
        self.end
    }

    #[must_use]
    pub const fn duration(self) -> FrameCount {
        FrameCount(self.end.0 - self.start.0)
    }

    #[must_use]
    pub const fn contains_position(self, position: FramePosition) -> bool {
        self.start.0 <= position.0 && position.0 < self.end.0
    }
}

#[cfg(test)]
mod tests {
    use crate::{DomainError, FrameCount, FramePosition, FrameRange, MAX_SAFE_FRAME};

    #[test]
    fn frame_ranges_are_half_open_and_non_empty() {
        for start in [0, 1, 47_999, MAX_SAFE_FRAME - 1] {
            let range = FrameRange::new(start, start + 1).expect("one-frame range");
            assert_eq!(range.start().get(), start);
            assert_eq!(range.end().get(), start + 1);
            assert_eq!(range.duration().get(), 1);
            assert!(range.contains_position(FramePosition::new(start).expect("safe frame")));
            assert!(!range.contains_position(FramePosition::new(start + 1).expect("safe frame")));
        }
    }

    #[test]
    fn empty_or_reversed_ranges_are_rejected() {
        for (start, end) in [(0, 0), (10, 10), (10, 9)] {
            assert!(matches!(
                FrameRange::new(start, end),
                Err(DomainError::EmptyFrameRange { .. })
            ));
        }
    }

    #[test]
    fn frame_math_stays_within_safe_integer_bounds() {
        assert!(FramePosition::new(MAX_SAFE_FRAME + 1).is_err());
        assert!(FrameCount::new(MAX_SAFE_FRAME + 1).is_err());

        let start = FramePosition::new(MAX_SAFE_FRAME).expect("max safe frame");
        let one = FrameCount::new(1).expect("one frame");
        assert!(matches!(
            start.checked_add(one),
            Err(DomainError::FrameOverflow { .. })
        ));
    }
}

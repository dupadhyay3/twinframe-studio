//! The level meters of the mixer (AUD-01).

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use twinframe_core::SourceId;

/// The quiet end of the meters, in dB.
const FLOOR: f32 = -60.0;
/// How fast a meter falls, in dB per second: the default of OBS. Sound from files
/// comes in pieces, and the meter must not fall to the floor between them.
const FALL: f32 = 23.5;

#[derive(Debug)]
pub struct Levels {
    shown: BTreeMap<SourceId, f32>,
    updated: Instant,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            shown: BTreeMap::new(),
            updated: Instant::now(),
        }
    }
}

impl Levels {
    /// What to show, for the loudest peaks since the last call.
    pub fn show(
        &mut self,
        peaks: impl Iterator<Item = (SourceId, f32)>,
    ) -> &BTreeMap<SourceId, f32> {
        let passed = self.updated.elapsed();
        self.updated = Instant::now();
        self.fall(peaks, passed);
        &self.shown
    }

    fn fall(&mut self, peaks: impl Iterator<Item = (SourceId, f32)>, passed: Duration) {
        let before = std::mem::take(&mut self.shown);
        self.shown = peaks
            .map(|(id, peak)| {
                let old = before.get(&id).copied().unwrap_or(FLOOR);
                let fallen = old - FALL * passed.as_secs_f32();
                (id, peak.max(fallen).clamp(FLOOR, 0.0))
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rises_at_once_and_falls_slowly() {
        let mut levels = Levels::default();
        let mut show = |peak| {
            levels.fall([(SourceId(1), peak)].into_iter(), Duration::from_secs(1));
            levels.shown[&SourceId(1)]
        };
        assert_eq!(show(f32::NEG_INFINITY), FLOOR);
        assert_eq!(show(-10.0), -10.0);
        assert_eq!(show(f32::NEG_INFINITY), -10.0 - FALL);
        assert_eq!(show(-5.0), -5.0);
        assert_eq!(show(3.0), 0.0);
    }

    #[test]
    fn forgets_sources_that_are_gone() {
        let mut levels = Levels::default();
        levels.fall([(SourceId(1), -5.0)].into_iter(), Duration::ZERO);
        levels.fall(std::iter::empty(), Duration::ZERO);
        assert!(levels.shown.is_empty());
    }
}

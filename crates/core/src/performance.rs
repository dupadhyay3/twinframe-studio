//! Finds settings that a computer can keep up with (LOW-02, LOW-04, PERF-02).

use std::collections::VecDeque;

use crate::{Layout, OutputSettings, Settings};

/// Quality, frame rate and the bitrate that suits them, from heavy to light.
const STEPS: [(u32, u32, u32); 5] = [
    (1080, 60, 6000),
    (1080, 30, 4500),
    (720, 60, 4500),
    (720, 30, 3000),
    (480, 30, 1500),
];

impl Settings {
    /// The next lighter settings, in the order of PERF-02. `None` for the
    /// lightest ones.
    pub fn lighter(&self) -> Option<Self> {
        let step = STEPS
            .iter()
            .find(|&&(quality, fps, _)| (quality, fps) < (self.highest_quality(), self.fps))?;
        Some(self.at_most(*step))
    }

    /// What the test of a computer tries, best first. A bitrate that the user
    /// chose is never raised.
    pub fn test_steps(&self) -> Vec<Self> {
        let best = |output: &OutputSettings| OutputSettings {
            quality: STEPS[0].0,
            bitrate_kbps: output.bitrate_kbps.max(STEPS[0].2),
        };
        let first = Self {
            fps: STEPS[0].1,
            horizontal: best(&self.horizontal),
            vertical: best(&self.vertical),
            low_end: false,
            ..self.clone()
        };
        let low_end = Self {
            low_end: true,
            ..first.clone()
        };
        let lighter = STEPS[1..].iter().map(|&step| low_end.at_most(step));
        let mut steps = vec![first, low_end.clone()];
        steps.extend(lighter);
        steps
    }

    /// Such as "1080p at 60 frames per second".
    pub fn quality_name(&self) -> String {
        format!(
            "{}p at {} frames per second",
            self.highest_quality(),
            self.fps
        )
    }

    fn highest_quality(&self) -> u32 {
        let qualities = self.layouts().map(|layout| self.output(layout).quality);
        qualities.max().unwrap_or_default()
    }

    fn at_most(&self, (quality, fps, bitrate_kbps): (u32, u32, u32)) -> Self {
        let limit = |layout| {
            let output = self.output(layout);
            OutputSettings {
                quality: output.quality.min(quality),
                bitrate_kbps: output.bitrate_kbps.min(bitrate_kbps),
            }
        };
        Self {
            fps,
            horizontal: limit(Layout::Horizontal),
            vertical: limit(Layout::Vertical),
            low_end: true,
            ..self.clone()
        }
    }
}

/// Notices when too many frames are lost over some time, not for a short moment.
#[derive(Debug, Default)]
pub struct FrameWatch {
    /// Lost frames and all frames, counted from the start. One pair a second.
    samples: VecDeque<(u64, u64)>,
}

impl FrameWatch {
    const SECONDS: usize = 15;
    /// More than this share is a problem. The goal is 0.5% (PERF-01).
    const LIMIT: f64 = 0.01;

    /// Call this once a second with the counters. Returns the lost share if it
    /// is too high.
    pub fn add(&mut self, lost: u64, all: u64) -> Option<f64> {
        if self
            .samples
            .back()
            .is_some_and(|last| lost < last.0 || all < last.1)
        {
            // The counters started again.
            self.samples.clear();
        }
        self.samples.push_back((lost, all));
        if self.samples.len() <= Self::SECONDS {
            return None;
        }
        let (lost_before, all_before) = self.samples.pop_front()?;
        let share = lost_share(lost - lost_before, all - all_before);
        (share > Self::LIMIT).then_some(share)
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

pub fn lost_share(lost: u64, all: u64) -> f64 {
    lost as f64 / all.max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gets_lighter_in_the_planned_order() {
        let mut settings = Settings::default();
        settings.vertical.quality = 720;
        let mut seen = Vec::new();
        while let Some(lighter) = settings.lighter() {
            settings = lighter;
            assert_eq!(settings.validate(), Ok(()));
            seen.push((settings.horizontal.quality, settings.fps));
        }
        assert_eq!(seen, [(1080, 30), (720, 60), (720, 30), (480, 30)]);
        assert_eq!(settings.horizontal.bitrate_kbps, 1500);
        assert_eq!(settings.vertical.quality, 480);
    }

    #[test]
    fn only_used_layouts_decide() {
        let mut settings = Settings::default();
        settings.horizontal.quality = 720;
        settings.fps = 30;
        // The vertical layout is still at 1080 but is not used.
        assert_eq!(settings.lighter().unwrap().horizontal.quality, 480);
    }

    #[test]
    fn tests_the_best_settings_first() {
        let settings = Settings {
            fps: 30,
            ..Settings::default()
        };
        let steps = settings.test_steps();
        assert_eq!(steps[0].quality_name(), "1080p at 60 frames per second");
        assert!(!steps[0].low_end && steps[1].low_end);
        assert_eq!(steps[1].quality_name(), steps[0].quality_name());
        assert_eq!(steps.len(), 6);
    }

    #[test]
    fn ignores_a_short_moment() {
        let mut watch = FrameWatch::default();
        for second in 0..100 {
            // Three late frames at once.
            let lost = if second < 50 { 0 } else { 3 };
            assert_eq!(watch.add(lost, second * 60), None);
        }
        let warning = (0..20).find_map(|second| watch.add(3 + second * 6, (100 + second) * 60));
        assert!(warning.is_some_and(|share| share > 0.01 && share < 0.1));
        assert_eq!(watch.add(0, 0), None, "the counters started again");
    }
}

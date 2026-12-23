//! Tries settings from heavy to light until the computer keeps up (UX-01,
//! LOW-01, LOW-02).

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use twinframe_core::{Settings, lost_share};
use twinframe_engine::{Engine, OutputId};

/// The first frames are slow while everything starts.
const WARM_UP: Duration = Duration::from_millis(1500);
const MEASURE: Duration = Duration::from_secs(4);
/// The highest share of lost frames that passes.
const LIMIT: f64 = 0.01;

pub struct HardwareTest {
    /// From the one that runs now to the lightest.
    steps: Vec<Settings>,
    count: usize,
    phase: Phase,
    /// What encoded the last step.
    encoder: Option<&'static str>,
}

enum Phase {
    /// The outputs of the last step have to end first.
    Start,
    WarmUp(Instant),
    /// With the frames at the start.
    Measure(Instant, (u64, u64)),
    Done(Box<Outcome>),
}

struct Outcome {
    settings: Settings,
    keeps_up: bool,
}

impl HardwareTest {
    pub fn new(settings: &Settings) -> Self {
        let steps = settings.test_steps();
        Self {
            count: steps.len(),
            steps,
            phase: Phase::Start,
            encoder: None,
        }
    }

    pub fn is_running(&self) -> bool {
        !matches!(self.phase, Phase::Done(_))
    }

    /// The settings to use, after the test.
    pub fn result(&self) -> Option<&Settings> {
        match &self.phase {
            Phase::Done(outcome) => Some(&outcome.settings),
            _ => None,
        }
    }

    /// Continues the test. Returns whether there is something new to show.
    pub fn tick(&mut self, engine: &mut Engine) -> bool {
        let step = &self.steps[0];
        let keeps_up = match self.phase {
            Phase::Start => {
                if engine.any_running() {
                    return false;
                }
                let mut layouts = step.layouts();
                if layouts.all(|layout| engine.start_test(layout, step).is_ok()) {
                    self.encoder = step.layouts().find_map(|l| engine.encoder_name(l));
                    self.phase = Phase::WarmUp(Instant::now());
                    return true;
                }
                false
            }
            Phase::WarmUp(start) => {
                if start.elapsed() > WARM_UP {
                    self.phase = Phase::Measure(Instant::now(), engine.lost_frames());
                }
                return false;
            }
            Phase::Measure(start, (lost, all)) => {
                if start.elapsed() < MEASURE {
                    return false;
                }
                let now = engine.lost_frames();
                lost_share(now.0.saturating_sub(lost), now.1.saturating_sub(all)) <= LIMIT
            }
            Phase::Done(_) => return false,
        };
        stop(engine);
        self.phase = if keeps_up || self.steps.len() == 1 {
            Phase::Done(Box::new(Outcome {
                settings: self.steps[0].clone(),
                keeps_up,
            }))
        } else {
            self.steps.remove(0);
            Phase::Start
        };
        true
    }

    pub fn state(&self) -> Value {
        let settings = &self.steps[0];
        json!({
            "isRunning": self.is_running(),
            "progress": (self.count - self.steps.len()) as f64 / self.count as f64,
            "quality": settings.quality_name(),
            "lowEnd": settings.low_end,
            "encoder": self.encoder,
            "keepsUp": matches!(&self.phase, Phase::Done(outcome) if outcome.keeps_up),
        })
    }
}

/// Ends the outputs of a test.
pub fn stop(engine: &mut Engine) {
    let running: Vec<_> = engine.output_status().map(|status| status.id).collect();
    for id in running {
        if matches!(id, OutputId::Test(_)) {
            engine.stop(id);
        }
    }
}

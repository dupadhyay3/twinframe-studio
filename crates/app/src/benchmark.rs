//! Encodes the current scene for a while, to see whether the computer keeps up
//! with a real stream (LOW-06, PERF-01).

use std::time::{Duration, Instant};

use obs::{CpuMeter, memory_use};
use serde_json::{Value, json};
use twinframe_core::{Settings, lost_share};
use twinframe_engine::{Engine, OutputError};

use crate::{hardware_test::stop, log};

/// The first frames are slow while everything starts.
const WARM_UP: Duration = Duration::from_secs(3);
/// The highest share of lost frames of the pass test in `requirements.md`.
const LIMIT: f64 = 0.005;

pub struct Benchmark {
    length: Duration,
    description: String,
    phase: Phase,
}

enum Phase {
    WarmUp(Instant),
    Measure(Measurement),
    Done(Report),
}

struct Measurement {
    started: Instant,
    lost: u64,
    all: u64,
    memory: u64,
    cpu: Option<CpuMeter>,
}

struct Report {
    lost_share: f64,
    cpu: Option<f64>,
    /// In MB, at the start and at the end.
    memory: [u64; 2],
}

impl Benchmark {
    pub fn start(
        engine: &mut Engine,
        settings: &Settings,
        length: Duration,
    ) -> Result<Self, OutputError> {
        for layout in settings.layouts() {
            if let Err(error) = engine.start_test(layout, settings) {
                stop(engine);
                return Err(error);
            }
        }
        let encoder = settings.layouts().find_map(|l| engine.encoder_name(l));
        let description = format!(
            "{}, encoded by the {}",
            settings.quality_name(),
            encoder.unwrap_or("processor")
        );
        Ok(Self {
            length,
            description,
            phase: Phase::WarmUp(Instant::now()),
        })
    }

    pub fn is_running(&self) -> bool {
        !matches!(self.phase, Phase::Done(_))
    }

    /// Continues the test. Call it often.
    pub fn tick(&mut self, engine: &mut Engine) {
        match &mut self.phase {
            Phase::WarmUp(start) if start.elapsed() >= WARM_UP => {
                let (lost, all) = engine.lost_frames();
                self.phase = Phase::Measure(Measurement {
                    started: Instant::now(),
                    lost,
                    all,
                    memory: memory_use(),
                    cpu: CpuMeter::new(),
                });
            }
            Phase::Measure(start) if start.started.elapsed() >= self.length => {
                let (lost, all) = engine.lost_frames();
                let report = Report {
                    lost_share: lost_share(
                        lost.saturating_sub(start.lost),
                        all.saturating_sub(start.all),
                    ),
                    cpu: start.cpu.as_mut().map(CpuMeter::percent),
                    memory: [start.memory, memory_use()].map(|bytes| bytes / 1_048_576),
                };
                stop(engine);
                log::info(&format!(
                    "test of {} minutes, {}: {:.2}% of the frames lost, processor {:.0}%, \
                     memory {} MB, then {} MB",
                    self.length.as_secs() / 60,
                    self.description,
                    report.lost_share * 100.0,
                    report.cpu.unwrap_or_default(),
                    report.memory[0],
                    report.memory[1],
                ));
                self.phase = Phase::Done(report);
            }
            _ => {}
        }
    }

    pub fn state(&self) -> Value {
        let progress = match &self.phase {
            Phase::WarmUp(_) => 0.0,
            Phase::Measure(start) => {
                start.started.elapsed().as_secs_f64() / self.length.as_secs_f64()
            }
            Phase::Done(_) => 1.0,
        };
        json!({
            "isRunning": self.is_running(),
            "minutes": self.length.as_secs() / 60,
            // Whole per cents, so that it does not change all the time.
            "progress": (progress * 100.0).round() / 100.0,
            "description": self.description,
            "report": match &self.phase {
                Phase::Done(report) => Some(json!({
                    "passes": report.lost_share <= LIMIT,
                    "lostPercent": report.lost_share * 100.0,
                    "cpu": report.cpu,
                    "memoryMb": report.memory,
                })),
                _ => None,
            },
        })
    }
}

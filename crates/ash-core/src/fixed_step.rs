use std::time::Duration;

/// Integer-nanosecond fixed-step accumulator. Simulation code never receives frame delta.
#[derive(Debug, Clone)]
pub struct FixedStepper {
    step_ns: u64,
    accumulator_ns: u64,
    max_steps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepBatch {
    pub steps: u32,
    pub dropped_ns: u64,
    pub interpolation_numerator: u64,
}

impl FixedStepper {
    pub fn new(step: Duration, max_steps: u32) -> Self {
        assert!(!step.is_zero(), "fixed step must be non-zero");
        assert!(max_steps > 0, "max_steps must be non-zero");
        Self {
            step_ns: step.as_nanos().min(u64::MAX as u128) as u64,
            accumulator_ns: 0,
            max_steps,
        }
    }

    pub fn advance(&mut self, frame_time: Duration) -> StepBatch {
        self.accumulator_ns = self
            .accumulator_ns
            .saturating_add(frame_time.as_nanos().min(u64::MAX as u128) as u64);
        let available = self.accumulator_ns / self.step_ns;
        let steps = available.min(self.max_steps as u64) as u32;
        self.accumulator_ns -= u64::from(steps) * self.step_ns;

        let mut dropped_ns = 0;
        if self.accumulator_ns >= self.step_ns {
            dropped_ns = self.accumulator_ns - (self.accumulator_ns % self.step_ns);
            self.accumulator_ns %= self.step_ns;
        }

        StepBatch {
            steps,
            dropped_ns,
            interpolation_numerator: self.accumulator_ns,
        }
    }

    pub fn step_duration(&self) -> Duration {
        Duration::from_nanos(self.step_ns)
    }
}

#[cfg(test)]
mod tests {
    use super::FixedStepper;
    use std::time::Duration;

    #[test]
    fn accumulates_partial_frames() {
        let mut clock = FixedStepper::new(Duration::from_millis(20), 5);
        assert_eq!(clock.advance(Duration::from_millis(10)).steps, 0);
        let batch = clock.advance(Duration::from_millis(10));
        assert_eq!(batch.steps, 1);
        assert_eq!(batch.interpolation_numerator, 0);
    }

    #[test]
    fn caps_catch_up_and_reports_dropped_time() {
        let mut clock = FixedStepper::new(Duration::from_millis(10), 3);
        let batch = clock.advance(Duration::from_millis(100));
        assert_eq!(batch.steps, 3);
        assert_eq!(batch.dropped_ns, 70_000_000);
    }
}

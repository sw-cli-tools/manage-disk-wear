//! Wear forecasting: velocity (percentage points per day, TB per
//! day) from at least two stored samples. Projected threshold
//! dates are built on it by the callers that know the threshold
//! (`docs/features.md` STA-2, STA-3).
//!
//! Modules: `velocity` (how fast a drive wears, from a series).

pub mod velocity;

pub use velocity::{Velocity, velocity};

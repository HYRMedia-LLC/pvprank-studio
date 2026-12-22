use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Excellent,
    Good,
    AboveTarget,
    NeedsReview,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub value: Option<f64>,
    pub excellent: f64,
    pub good: f64,
    pub review_above: f64,
    pub band: Band,
}

impl Target {
    fn new(value: Option<f64>, excellent: f64, good: f64, review_above: f64) -> Self {
        let band = match value {
            None => Band::Unavailable,
            Some(v) if v <= excellent => Band::Excellent,
            Some(v) if v <= good => Band::Good,
            Some(v) if v <= review_above => Band::AboveTarget,
            Some(_) => Band::NeedsReview,
        };
        Self {
            value,
            excellent,
            good,
            review_above,
            band,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub hard_pairs: Target,
    pub pressure: Target,
    pub cycle_exposure: Target,
    pub met: usize,
}

impl Balance {
    pub fn assess(hard_pairs: f64, pressure: f64, cycle_exposure: Option<f64>) -> Self {
        let hard_pairs = Target::new(Some(hard_pairs), 0.40, 0.45, 0.50);
        let pressure = Target::new(Some(pressure), 0.40, 0.50, 0.60);
        let cycle_exposure = Target::new(cycle_exposure, 0.03, 0.04, 0.05);
        let met = [hard_pairs, pressure, cycle_exposure]
            .iter()
            .filter(|t| matches!(t.band, Band::Excellent | Band::Good))
            .count();
        Self {
            hard_pairs,
            pressure,
            cycle_exposure,
            met,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutoffs_are_inclusive_and_use_unrounded_values() {
        for (balance, band, met) in [
            (Balance::assess(0.40, 0.40, Some(0.03)), Band::Excellent, 3),
            (Balance::assess(0.45, 0.50, Some(0.04)), Band::Good, 3),
            (
                Balance::assess(0.450001, 0.500001, Some(0.040001)),
                Band::AboveTarget,
                0,
            ),
            (
                Balance::assess(0.50, 0.60, Some(0.05)),
                Band::AboveTarget,
                0,
            ),
            (
                Balance::assess(0.500001, 0.600001, Some(0.050001)),
                Band::NeedsReview,
                0,
            ),
        ] {
            assert_eq!(balance.met, met);
            for target in [balance.hard_pairs, balance.pressure, balance.cycle_exposure] {
                assert_eq!(target.band, band);
            }
        }
        let small = Balance::assess(0.40, 0.50, None);
        assert_eq!(small.cycle_exposure.band, Band::Unavailable);
        assert_eq!(small.met, 2);
    }
}

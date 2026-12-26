use std::sync::atomic::{AtomicI32, Ordering};

pub struct TunableParam {
    pub name: &'static str,
    pub default: i32,
    pub min: i32,
    pub max: i32,
    value: AtomicI32,
}

impl TunableParam {
    pub const fn new(name: &'static str, default: i32, min: i32, max: i32) -> Self {
        Self {
            name,
            default,
            min,
            max,
            value: AtomicI32::new(default),
        }
    }

    #[inline(always)]
    pub fn get(&self) -> i32 {
        self.value.load(Ordering::Relaxed)
    }

    pub fn set(&self, value: i32) {
        self.value
            .store(value.clamp(self.min, self.max), Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn reset(&self) {
        self.value.store(self.default, Ordering::Relaxed);
    }

    pub fn uci_option_line(&self) -> String {
        format!(
            "option name {} type spin default {} min {} max {}",
            self.name, self.default, self.min, self.max
        )
    }
}

pub static LMR_BASE: TunableParam = TunableParam::new("LmrBase", 50, 0, 150);
pub static LMR_DIV: TunableParam = TunableParam::new("LmrDiv", 195, 100, 350);
pub static RFP_MARGIN: TunableParam = TunableParam::new("RfpMargin", 150, 40, 250);
pub static FP_MARGIN: TunableParam = TunableParam::new("FpMargin", 150, 40, 250);
pub static LMP_BASE: TunableParam = TunableParam::new("LmpBase", 3, 1, 8);

pub static ALL_PARAMS: [&TunableParam; 5] =
    [&LMR_BASE, &LMR_DIV, &RFP_MARGIN, &FP_MARGIN, &LMP_BASE];

#[inline(always)]
pub fn lmr_base() -> f64 {
    LMR_BASE.get() as f64 / 100.0
}

#[inline(always)]
pub fn lmr_div() -> f64 {
    LMR_DIV.get() as f64 / 100.0
}

#[inline(always)]
pub fn rfp_margin() -> i16 {
    RFP_MARGIN.get() as i16
}

#[inline(always)]
pub fn fp_margin() -> i16 {
    FP_MARGIN.get() as i16
}

#[inline(always)]
pub fn lmp_base() -> usize {
    LMP_BASE.get() as usize
}

pub fn set_by_name(name: &str, value: i32) -> bool {
    for param in ALL_PARAMS {
        if param.name.eq_ignore_ascii_case(name) {
            param.set(value);
            return true;
        }
    }
    false
}

#[cfg(test)]
pub fn reset_all() {
    for param in ALL_PARAMS {
        param.reset();
    }
}

#[cfg(test)]
pub(crate) struct TestParamGuard<'a> {
    _guard: std::sync::MutexGuard<'a, ()>,
}

#[cfg(test)]
impl Drop for TestParamGuard<'_> {
    fn drop(&mut self) {
        reset_all();
    }
}

#[cfg(test)]
pub(crate) fn lock_for_test() -> TestParamGuard<'static> {
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    TestParamGuard { _guard: guard }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::lmr;

    #[test]
    fn defaults_match_original_hardcoded_values() {
        let _guard = lock_for_test();

        assert_eq!(LMR_BASE.get(), 50);
        assert_eq!(LMR_DIV.get(), 195);
        assert_eq!(RFP_MARGIN.get(), 150);
        assert_eq!(FP_MARGIN.get(), 150);
        assert_eq!(LMP_BASE.get(), 3);

        assert_eq!(lmr_base(), 0.5_f64);
        assert_eq!(lmr_div(), 1.95_f64);
        assert_eq!(rfp_margin(), 150_i16);
        assert_eq!(fp_margin(), 150_i16);
        assert_eq!(lmp_base(), 3_usize);
    }

    #[test]
    fn lmr_reduction_matches_original_formula_at_defaults() {
        let _guard = lock_for_test();

        for depth in 3u8..=20 {
            for moves in 3usize..=40 {
                let d = depth as f64;
                let m = moves as f64;
                let expected = ((0.5 + (d.ln() * m.ln() / 1.95)).round() as u8).min(depth - 1);
                assert_eq!(
                    lmr::get_reduction(depth, moves),
                    expected,
                    "mismatch for depth={depth}, moves={moves}"
                );
            }
        }
    }

    #[test]
    fn lmr_reduction_uses_updated_params() {
        let _guard = lock_for_test();

        let default_red = lmr::get_reduction(10, 15);
        LMR_BASE.set(150);
        LMR_DIV.set(100);
        let higher_red = lmr::get_reduction(10, 15);
        assert!(higher_red > default_red);

        LMR_BASE.set(0);
        LMR_DIV.set(350);
        let lower_red = lmr::get_reduction(10, 15);
        assert!(lower_red < default_red);
    }

    #[test]
    fn uci_option_lines_use_single_word_names_and_bounds() {
        let lines: Vec<String> = ALL_PARAMS.iter().map(|p| p.uci_option_line()).collect();
        assert_eq!(
            lines,
            vec![
                "option name LmrBase type spin default 50 min 0 max 150",
                "option name LmrDiv type spin default 195 min 100 max 350",
                "option name RfpMargin type spin default 150 min 40 max 250",
                "option name FpMargin type spin default 150 min 40 max 250",
                "option name LmpBase type spin default 3 min 1 max 8",
            ]
        );
    }

    #[test]
    fn set_by_name_clamps_and_handles_case_insensitivity() {
        let _guard = lock_for_test();

        assert!(set_by_name("lmrbase", -20));
        assert_eq!(LMR_BASE.get(), 0);
        assert!(set_by_name("LMRBASE", 500));
        assert_eq!(LMR_BASE.get(), 150);
        assert!(set_by_name("LmrBase", 75));
        assert_eq!(LMR_BASE.get(), 75);

        assert!(!set_by_name("DoesNotExist", 42));
    }
}

use crate::report::Report;

#[cfg_attr(coverage_nightly, coverage(off))]
impl Default for Report {
    fn default() -> Self {
        Report { start: 1 }
    }
}

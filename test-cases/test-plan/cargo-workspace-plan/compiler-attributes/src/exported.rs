use crate::report::Report;

#[automatically_derived]
impl Clone for Report {
    fn clone(&self) -> Self {
        Report { start: self.start }
    }
}

#[unsafe(no_mangle)]
extern "C" fn demo_first() -> u64 {
    1
}

#[cfg_attr(unix, unsafe(export_name = "demo_other"))]
extern "C" fn second() -> u64 {
    2
}

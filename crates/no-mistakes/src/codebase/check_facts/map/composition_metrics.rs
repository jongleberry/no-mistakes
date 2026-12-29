use super::CheckFactMap;

thread_local! {
    static COMPOSITIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn record() {
    COMPOSITIONS.with(|count| count.set(count.get() + 1));
}

pub(super) fn count() -> usize {
    COMPOSITIONS.with(std::cell::Cell::get)
}

macro_rules! record_view_composition {
    () => {
        composition_metrics::record()
    };
}

impl CheckFactMap {
    #[doc(hidden)]
    pub fn view_composition_count() -> usize {
        count()
    }
}

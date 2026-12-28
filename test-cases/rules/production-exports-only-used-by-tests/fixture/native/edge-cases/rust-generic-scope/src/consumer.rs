use crate::tools::*;

fn run<crop: Default>() {
    let _ = crop::default();
    {
        use crate::tools::crop;
        crop::inner();
    }
}

struct Garden<T>(T);

impl<crop: Clone> Garden<crop> {
    fn copy(&self) {
        let _ = crop::clone(&self.0);
    }
}

trait Harvest<crop: Season> {
    fn collect() {
        crop::harvest();
    }
}

fn outside() {
    crop::outside();
}

#[test]
fn check() {
    crop::seasonal();
    crop::default();
    crop::clone();
    crop::harvest();
    crop::outside();
    crop::inner();
}

trait Season {
    fn seasonal();
    fn harvest();
}

fn season<#[cfg(feature = "local")] crop: Season>() {
    crop::seasonal();
}

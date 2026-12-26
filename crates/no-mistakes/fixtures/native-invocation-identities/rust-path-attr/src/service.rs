#[cfg(not(test))]
mod clock;
#[cfg(test)]
#[path = "service/fake_clock.rs"]
mod clock;

#[cfg(not(feature = "disabled"))]
mod meter;
#[cfg(feature = "disabled")]
#[path = "service/meter_disabled.rs"]
mod meter;

pub use clock::*;

pub mod steady_clock {
    pub fn steady_now() -> u64 {
        7
    }
}

pub fn tick() -> u64 {
    clock::now()
}

pub fn tick_via_glob() -> u64 {
    use clock::*;
    now()
}

pub fn tick_via_single_glob() -> u64 {
    use steady_clock::*;
    steady_now()
}

pub fn measure() -> u64 {
    meter::record()
}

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

pub fn tick() -> u64 {
    clock::now()
}

pub fn measure() -> u64 {
    meter::record()
}

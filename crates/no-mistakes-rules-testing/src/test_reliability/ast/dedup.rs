use super::{Location, Shape};

/// A setting that some configuration proves needs no second, unverified result
/// from another one within the same call or configuration slice `start..`.
pub(super) fn drop_repeated_unverified(locations: &mut Vec<Location>, start: usize) {
    let slice = &locations[start..];
    if !slice.iter().any(|loc| {
        matches!(
            loc.shape,
            Shape::ReplaceableRetry(..) | Shape::ReplaceableSerial(_) | Shape::UnreadSerial(_)
        )
    }) {
        return;
    }
    let mut proven_retries = rustc_hash::FxHashSet::default();
    let mut proven_serial = rustc_hash::FxHashSet::default();
    for known in slice {
        match known.shape {
            Shape::Retry(target, count) => {
                proven_retries.insert((target, count, known.line, known.project.clone()));
            }
            Shape::Serial(target) => {
                proven_serial.insert((target, known.line, known.project.clone()));
            }
            _ => {}
        }
    }
    let mut write = start;
    for read in start..locations.len() {
        let loc = &locations[read];
        let drop_it = match loc.shape {
            Shape::ReplaceableRetry(target, count) => {
                proven_retries.contains(&(target, count, loc.line, loc.project.clone()))
            }
            Shape::ReplaceableSerial(target) | Shape::UnreadSerial(target) => {
                proven_serial.contains(&(target, loc.line, loc.project.clone()))
            }
            _ => false,
        };
        if !drop_it {
            locations.swap(write, read);
            write += 1;
        }
    }
    locations.truncate(write);
}

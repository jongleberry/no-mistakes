//! Track every matching allowance across parallel rule evaluations so the final audit can report stale entries.

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug)]
pub struct AllowUsage {
    used: Vec<AtomicBool>,
    inconclusive: Vec<AtomicBool>,
}

impl AllowUsage {
    pub fn new(count: usize) -> Self {
        Self {
            used: (0..count).map(|_| AtomicBool::new(false)).collect(),
            inconclusive: (0..count).map(|_| AtomicBool::new(false)).collect(),
        }
    }

    pub fn suppress(&self, matches: impl Iterator<Item = bool>) -> bool {
        let mut suppressed = false;
        for (used, matched) in self.used.iter().zip(matches) {
            if matched {
                used.store(true, Ordering::Relaxed);
                suppressed = true;
            }
        }
        suppressed
    }

    pub fn mark(&self, index: usize) {
        self.used[index].store(true, Ordering::Relaxed);
    }

    pub fn inconclusive(&self, index: usize) {
        self.inconclusive[index].store(true, Ordering::Relaxed);
    }

    pub fn mark_inconclusive(&self, matches: impl Iterator<Item = bool>) {
        for (inconclusive, matched) in self.inconclusive.iter().zip(matches) {
            if matched {
                inconclusive.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn record(&self, evidence: impl Iterator<Item = (bool, bool)>) {
        for (index, (used, inconclusive)) in evidence.enumerate() {
            if used {
                self.mark(index);
            }
            if inconclusive {
                self.inconclusive(index);
            }
        }
    }

    pub fn copy_marks_into(&self, other: &Self) {
        for index in 0..self.used.len() {
            if self.is_used(index) {
                other.mark(index);
            }
            if self.is_inconclusive(index) {
                other.inconclusive(index);
            }
        }
    }

    pub fn is_used(&self, index: usize) -> bool {
        self.used[index].load(Ordering::Relaxed)
    }

    pub fn is_inconclusive(&self, index: usize) -> bool {
        self.inconclusive[index].load(Ordering::Relaxed)
    }

    pub fn unused(&self) -> impl Iterator<Item = usize> + '_ {
        self.used
            .iter()
            .zip(&self.inconclusive)
            .enumerate()
            .filter_map(|(index, (used, inconclusive))| {
                (!used.load(Ordering::Relaxed) && !inconclusive.load(Ordering::Relaxed))
                    .then_some(index)
            })
    }
}

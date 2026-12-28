//! Array elements retain only fields whose complete shapes agree.
use super::Shape;
use crate::fx::FxHashMap;
use std::rc::Rc;

type Comparisons = FxHashMap<(*const (), *const ()), bool>;

impl Shape {
    pub(in super::super) fn common(self, other: Self) -> Self {
        let mut seen = Comparisons::default();
        if let (Self::Object(left), Self::Object(right)) = (&self, &other) {
            if Rc::ptr_eq(left, right) {
                return self;
            }
            let fields = left
                .iter()
                .filter(|(key, value)| {
                    right
                        .get(*key)
                        .is_some_and(|other| value.agrees(other, &mut seen))
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            return Self::Object(Rc::new(fields));
        }
        if self.agrees(&other, &mut seen) {
            self
        } else {
            Self::Unknown
        }
    }

    fn agrees(&self, other: &Self, seen: &mut Comparisons) -> bool {
        match (self, other) {
            (Self::Unknown, Self::Unknown) | (Self::Scalar, Self::Scalar) => true,
            (Self::Array(left), Self::Array(right)) => {
                compare(left, right, seen, |seen| left.agrees(right, seen))
            }
            (Self::Object(left), Self::Object(right)) => compare(left, right, seen, |seen| {
                left.len() == right.len()
                    && left.iter().all(|(key, value)| {
                        right
                            .get(key)
                            .is_some_and(|other| value.agrees(other, seen))
                    })
            }),
            _ => false,
        }
    }
}

// Both roots are borrowed through the comparison, keeping all Rc addresses live.
fn compare<T>(
    left: &Rc<T>,
    right: &Rc<T>,
    seen: &mut Comparisons,
    check: impl FnOnce(&mut Comparisons) -> bool,
) -> bool {
    if Rc::ptr_eq(left, right) {
        return true;
    }
    let pair = (Rc::as_ptr(left).cast(), Rc::as_ptr(right).cast());
    if let Some(answer) = seen.get(&pair) {
        return *answer;
    }
    let result = check(seen);
    seen.insert(pair, result);
    result
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "common_tests.rs"]
mod tests;

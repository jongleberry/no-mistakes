/// Correlation between reads of one immutable temporary-path binding.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SuffixChoice {
    /// Immutable initializer followed by enclosing factory calls, innermost first.
    pub binding: Vec<u32>,
    /// Bitset of alternative ordinals from `binding` that produced this path.
    pub ordinals: u32,
}

impl SuffixChoice {
    pub fn single(ordinal: usize, initializer: u32) -> Self {
        let Some(ordinals) = u32::try_from(ordinal)
            .ok()
            .and_then(|shift| 1u32.checked_shl(shift))
        else {
            return Self::default();
        };
        Self {
            binding: vec![initializer],
            ordinals,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.binding.is_empty()
    }

    pub fn clear(&mut self) {
        self.binding.clear();
        self.ordinals = 0;
    }

    pub fn merge(&mut self, other: &Self) {
        if !self.binding.is_empty() && self.binding == other.binding {
            self.ordinals |= other.ordinals;
        } else {
            self.clear();
        }
    }

    pub fn same_binding(&self, other: &Self) -> bool {
        !self.binding.is_empty() && self.binding == other.binding
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.same_binding(other) && (self.ordinals & other.ordinals) != 0
    }
}

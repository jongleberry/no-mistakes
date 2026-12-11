#[derive(Clone, Copy)]
pub(super) struct CallbackValue {
    pub(super) nullish: bool,
    pub(super) falsy_non_nullish: bool,
    pub(super) truthy: bool,
    thenable: bool,
}

impl CallbackValue {
    pub(super) const NULLISH: Self = Self {
        nullish: true,
        falsy_non_nullish: false,
        truthy: false,
        thenable: false,
    };
    pub(super) const FRESH_FUNCTION: Self = Self {
        nullish: false,
        falsy_non_nullish: false,
        truthy: true,
        thenable: false,
    };
    pub(super) const OBJECT: Self = Self {
        thenable: true,
        ..Self::FRESH_FUNCTION
    };
    pub(super) const UNKNOWN: Self = Self {
        nullish: true,
        falsy_non_nullish: true,
        truthy: true,
        thenable: true,
    };

    pub(super) fn from_known_callable(known: bool) -> Self {
        if known {
            Self::OBJECT
        } else {
            Self::UNKNOWN
        }
    }

    pub(super) fn union(self, other: Self) -> Self {
        Self {
            nullish: self.nullish || other.nullish,
            falsy_non_nullish: self.falsy_non_nullish || other.falsy_non_nullish,
            truthy: self.truthy || other.truthy,
            thenable: self.thenable || other.thenable,
        }
    }

    pub(super) fn non_nullish(self) -> Self {
        Self {
            nullish: false,
            ..self
        }
    }

    pub(super) fn only_truthy(self) -> Self {
        Self {
            nullish: false,
            falsy_non_nullish: false,
            ..self
        }
    }

    pub(super) fn only_falsy(self) -> Self {
        Self {
            truthy: false,
            thenable: false,
            ..self
        }
    }

    pub(super) fn awaited(self) -> Self {
        if self.thenable {
            Self::UNKNOWN
        } else {
            self
        }
    }
}

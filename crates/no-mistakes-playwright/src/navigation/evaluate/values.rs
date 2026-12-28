use super::instances::InstanceId;
use crate::navigation::ir::ExprId;

pub(super) type FileId = u32;
pub(super) type TextId = u32;
/// An expression, function or class of one file.
pub(super) type Site = (FileId, ExprId);

/// The module id of Playwright's own test package.
pub(super) const PLAYWRIGHT: FileId = FileId::MAX;

/// One thing a value can be. An object and an array stand for every value their
/// source creates, and an instance for every one its `new` expression creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Value {
    Unknown,
    Undefined,
    /// What `a && b` leaves when an `a` the analysis cannot read is falsy.
    Falsy,
    /// Marks a page fixture whose project base URL may be overridden.
    UnknownBase,
    Text(TextId),
    Function(Site, Receiver),
    Class(Site),
    Instance(InstanceId),
    Object(Site),
    Array(Site),
    Module(FileId),
    /// Playwright's `page`, or a value declared as one.
    Page,
    Playwright(super::playwright::Handle),
    /// Playwright's `Page` or `Frame` type.
    PageType,
    MergeTests,
    /// A test object or one of its members. `None` is Playwright's own `test`.
    Test(TestCall, Option<Site>),
    /// The fixtures a callback of this test object receives. A fixture's own
    /// callback also carries where it is defined, because its own name means
    /// the definition it overrides.
    Fixtures(Option<Site>, Option<(Option<Site>, TextId)>),
    /// The `use` callback of one fixture.
    Use(Option<Site>, TextId),
}

/// What calling a member of a test object does with its callbacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum TestCall {
    Run,
    /// Skipped tests and teardown hooks, which cannot reveal a broken page.
    Skip,
    Extend,
    UseOptions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Receiver {
    None,
    Class(Site),
    Instance(InstanceId),
    Object(Site),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Cell {
    Parameter(Site, u32),
    This(Site),
    Field(Receiver, TextId),
    /// The instances of a class that code the analysis sees creates.
    Instances(Site),
    /// Items of an array that a call created or a later write added.
    Items(Site),
    /// The test objects an `extend` or `mergeTests` call starts from.
    Parents(Site),
    /// An extension can replace the page base for its descendants.
    PageOverride(Site),
    Fixture(Option<Site>, TextId),
    /// Values `test.use` sets for a fixture.
    Option(TextId),
}

/// The rest become unknown. It is far above what a suite writes down, such as
/// the paths of a smoke test: `TEXTS` is what stops a path that builds on itself.
const LIMIT: usize = 4096;

/// A sorted set of possible values. Empty means that nothing was found yet.
/// Most sets hold one value, which needs no allocation.
#[derive(Clone, Debug, Default)]
pub(super) enum Values {
    #[default]
    Empty,
    One(Value),
    Many(Vec<Value>),
}

impl Values {
    pub(super) fn one(value: Value) -> Self {
        Self::One(value)
    }

    fn as_slice(&self) -> &[Value] {
        match self {
            Self::Empty => &[],
            Self::One(value) => std::slice::from_ref(value),
            Self::Many(values) => values,
        }
    }

    pub(super) fn insert(&mut self, value: Value) -> bool {
        let Err(index) = self.as_slice().binary_search(&value) else {
            return false;
        };
        match self {
            Self::Empty => *self = Self::One(value),
            Self::One(first) => {
                let mut values = vec![*first];
                values.insert(index, value);
                *self = Self::Many(values);
            }
            Self::Many(values) if values.len() < LIMIT || value == Value::Unknown => {
                values.insert(index, value);
            }
            Self::Many(_) => return self.insert(Value::Unknown),
        }
        true
    }

    pub(super) fn extend(&mut self, other: &Self) -> bool {
        if self.is_empty() && !other.is_empty() {
            self.clone_from(other);
            return true;
        }
        other
            .iter()
            .fold(false, |changed, value| self.insert(value) | changed)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Value> + '_ {
        self.as_slice().iter().copied()
    }

    pub(super) fn contains(&self, value: Value) -> bool {
        self.as_slice().contains(&value)
    }

    pub(super) fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// The values that are not `undefined`.
    pub(super) fn defined(&self) -> Self {
        let mut defined = Self::Empty;
        for value in self.iter().filter(|value| *value != Value::Undefined) {
            defined.insert(value);
        }
        defined
    }

    /// Whether some value here is known.
    pub(super) fn is_known(&self) -> bool {
        self.iter().any(|value| {
            !matches!(
                value,
                Value::Unknown | Value::UnknownBase | Value::Undefined | Value::Falsy
            )
        })
    }
}

/// The values a call passes. A call from unknown code passes unknown values.
pub(super) struct Arguments {
    pub given: Vec<Values>,
    /// What each position after the given ones can hold.
    pub missing: Values,
}

impl Arguments {
    pub(super) fn unknown() -> Self {
        Self {
            given: Vec::new(),
            missing: Values::one(Value::Unknown),
        }
    }

    pub(super) fn get(&self, index: usize) -> Values {
        self.given
            .get(index)
            .cloned()
            .unwrap_or_else(|| self.missing.clone())
    }

    /// Everything passed at `index` or after it.
    pub(super) fn from(&self, index: usize) -> Values {
        let mut values = self.missing.defined();
        for given in self.given.iter().skip(index) {
            values.extend(given);
        }
        values
    }
}

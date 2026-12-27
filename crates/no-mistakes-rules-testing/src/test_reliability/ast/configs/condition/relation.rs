use oxc_semantic::SymbolId;

#[derive(PartialEq, Eq)]
pub(super) enum MemberRoot {
    Symbol(SymbolId),
    Process,
    ImportMeta,
}

#[derive(PartialEq, Eq)]
pub(super) enum LiteralKey {
    Bool(bool),
    Null,
    Undefined,
    String(String),
    Number(u64),
}

impl LiteralKey {
    pub(super) fn is_truthy(&self) -> bool {
        match self {
            Self::Bool(val) => *val,
            Self::Null | Self::Undefined => false,
            Self::String(s) => !s.is_empty(),
            Self::Number(bits) => f64::from_bits(*bits) != 0.0,
        }
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum ConditionKey {
    Symbol(SymbolId),
    Member(MemberRoot, Vec<String>),
    StrictEq(Box<ConditionKey>, LiteralKey),
}

pub(super) enum KeyRelation {
    Forced(bool),
    Independent,
    Uncomparable,
}

fn base_subject(key: &ConditionKey) -> &ConditionKey {
    match key {
        ConditionKey::StrictEq(subject, _) => subject,
        subject => subject,
    }
}

pub(super) fn is_independent_root(key: &ConditionKey) -> bool {
    matches!(
        key,
        ConditionKey::Member(MemberRoot::Process | MemberRoot::ImportMeta, props)
            if props.len() == 2 && props[0] == "env"
    )
}

pub(super) fn compare_keys(
    known: &ConditionKey,
    known_taken: bool,
    inner: &ConditionKey,
    inner_taken: bool,
) -> KeyRelation {
    if known == inner {
        return KeyRelation::Forced(known_taken == inner_taken);
    }
    if let (ConditionKey::StrictEq(s1, l1), ConditionKey::StrictEq(s2, l2)) = (known, inner) {
        if s1 == s2 && l1 != l2 {
            return if known_taken {
                KeyRelation::Forced(!inner_taken)
            } else if matches!((l1, l2), (LiteralKey::Bool(_), LiteralKey::Bool(_)))
                || !is_independent_root(s1)
            {
                KeyRelation::Uncomparable
            } else {
                KeyRelation::Independent
            };
        }
    }
    if let ConditionKey::StrictEq(subject, lit) = inner {
        if known == subject.as_ref() {
            return if known_taken != lit.is_truthy() {
                KeyRelation::Forced(!inner_taken)
            } else {
                KeyRelation::Uncomparable
            };
        }
    }
    if let ConditionKey::StrictEq(subject, lit) = known {
        if known_taken && inner == subject.as_ref() {
            return KeyRelation::Forced(lit.is_truthy() == inner_taken);
        }
    }
    if base_subject(known) == base_subject(inner) {
        return KeyRelation::Uncomparable;
    }
    if !is_independent_root(base_subject(known)) || !is_independent_root(base_subject(inner)) {
        return KeyRelation::Uncomparable;
    }
    KeyRelation::Independent
}

const PREDEFINED: &[(&str, &str)] = &[
    ("bool", "Boolean"),
    ("byte", "Byte"),
    ("sbyte", "SByte"),
    ("short", "Int16"),
    ("ushort", "UInt16"),
    ("int", "Int32"),
    ("uint", "UInt32"),
    ("long", "Int64"),
    ("ulong", "UInt64"),
    ("nint", "IntPtr"),
    ("nuint", "UIntPtr"),
    ("char", "Char"),
    ("float", "Single"),
    ("double", "Double"),
    ("decimal", "Decimal"),
    ("object", "Object"),
    ("string", "String"),
];

pub(super) fn predefined_receiver(raw: &str) -> Option<&'static str> {
    PREDEFINED
        .iter()
        .find_map(|&(keyword, name)| (keyword == raw).then_some(name))
}

pub(in crate::codebase::dotnet) fn framework_type(path: &str) -> bool {
    let path = path.strip_prefix("global::").unwrap_or(path);
    path.strip_prefix("System.")
        .is_some_and(|name| name == "Type" || PREDEFINED.iter().any(|&(_, ty)| ty == name))
}

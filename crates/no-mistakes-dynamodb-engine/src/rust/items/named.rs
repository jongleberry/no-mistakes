use syn::{GenericArgument, PathArguments, Type};

/// The parts of a declared type the resolver reads: a path behind any
/// references, and its first type argument.
pub(super) struct Named {
    pub(super) path: Vec<String>,
    pub(super) absolute: bool,
    /// Whether any segment carries generic arguments.
    pub(super) generic: bool,
    pub(super) argument: Option<Box<Named>>,
}

impl Named {
    pub(super) fn from_type(mut ty: &Type) -> Option<Self> {
        let path = loop {
            ty = match ty {
                Type::Reference(reference) => &reference.elem,
                Type::Paren(paren) => &paren.elem,
                Type::Group(group) => &group.elem,
                Type::Path(path) if path.qself.is_none() => break &path.path,
                _ => return None,
            };
        };
        let argument = match &path.segments.last()?.arguments {
            PathArguments::AngleBracketed(args) => match args.args.first() {
                Some(GenericArgument::Type(held)) => Self::from_type(held).map(Box::new),
                _ => None,
            },
            _ => None,
        };
        Some(Self {
            path: path.segments.iter().map(|s| s.ident.to_string()).collect(),
            absolute: path.leading_colon.is_some(),
            generic: path.segments.iter().any(|s| !s.arguments.is_none()),
            argument,
        })
    }
}

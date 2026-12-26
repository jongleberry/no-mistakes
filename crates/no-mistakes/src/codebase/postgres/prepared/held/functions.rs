use syn::{Ident, ImplItem, ImplItemFn, Item, ItemFn, Type, UseTree};

#[derive(Clone, Copy)]
pub(super) enum Function<'a> {
    Free(&'a ItemFn),
    Method {
        function: &'a ImplItemFn,
        owner: Option<&'a Ident>,
    },
}

impl<'a> Function<'a> {
    pub(super) fn sig(self) -> &'a syn::Signature {
        match self {
            Self::Free(f) => &f.sig,
            Self::Method { function, .. } => &function.sig,
        }
    }

    pub(super) fn block(self) -> &'a syn::Block {
        match self {
            Self::Free(f) => &f.block,
            Self::Method { function, .. } => &function.block,
        }
    }

    pub(super) fn owner(self) -> Option<&'a Ident> {
        match self {
            Self::Free(_) => None,
            Self::Method { owner, .. } => owner,
        }
    }
}

pub(super) struct Module<'a> {
    pub items: &'a [Item],
    pub parent: Option<usize>,
    pub inherits_parent: bool,
    pub free: Vec<&'a ItemFn>,
    pub methods: Vec<(&'a Ident, &'a ImplItemFn, bool)>,
}

pub(super) struct ScopedFunction<'a> {
    pub module: usize,
    pub function: Function<'a>,
}

pub(super) struct Functions<'a> {
    pub modules: Vec<Module<'a>>,
    pub functions: Vec<ScopedFunction<'a>>,
}

pub(super) fn collect(file: &syn::File) -> Functions<'_> {
    let mut modules = Vec::new();
    let mut functions = Vec::new();
    walk(&file.items, &mut modules, &mut functions, None);
    Functions { modules, functions }
}

fn owner_name(ty: &Type) -> Option<&Ident> {
    let Type::Path(path) = ty else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    path.path.segments.last().map(|segment| &segment.ident)
}

fn inherits_parent(items: &[Item]) -> bool {
    items.iter().any(|item| {
        let Item::Use(import) = item else {
            return false;
        };
        super_glob(&import.tree)
    })
}

fn super_glob(tree: &UseTree) -> bool {
    let UseTree::Path(path) = tree else {
        return false;
    };
    if path.ident != "super" {
        return false;
    }
    match &*path.tree {
        UseTree::Glob(_) => true,
        UseTree::Group(group) => group
            .items
            .iter()
            .any(|item| matches!(item, UseTree::Glob(_))),
        _ => false,
    }
}

fn walk<'a>(
    items: &'a [Item],
    modules: &mut Vec<Module<'a>>,
    functions: &mut Vec<ScopedFunction<'a>>,
    parent: Option<usize>,
) {
    let module = modules.len();
    modules.push(Module {
        items,
        parent,
        inherits_parent: inherits_parent(items),
        free: Vec::new(),
        methods: Vec::new(),
    });
    for item in items {
        match item {
            Item::Fn(f) => {
                modules[module].free.push(f);
                functions.push(ScopedFunction {
                    module,
                    function: Function::Free(f),
                });
            }
            Item::Impl(implementation) => {
                let impl_owner = owner_name(&implementation.self_ty);
                let inherent = implementation.trait_.is_none();
                for child in &implementation.items {
                    let ImplItem::Fn(method) = child else {
                        continue;
                    };
                    if let Some(owner) = impl_owner {
                        modules[module].methods.push((owner, method, inherent));
                    }
                    functions.push(ScopedFunction {
                        module,
                        function: Function::Method {
                            function: method,
                            owner: impl_owner,
                        },
                    });
                }
            }
            Item::Mod(nested) => {
                if let Some((_, items)) = &nested.content {
                    walk(items, modules, functions, Some(module));
                }
            }
            _ => {}
        }
    }
}

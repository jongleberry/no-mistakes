use syn::{Ident, ImplItem, ImplItemFn, Item, ItemFn, Type};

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
    pub free: Vec<&'a ItemFn>,
    pub methods: Vec<(&'a Ident, &'a ImplItemFn)>,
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
    walk(&file.items, &mut modules, &mut functions);
    Functions { modules, functions }
}

fn owner_name(ty: &Type) -> Option<&Ident> {
    let Type::Path(path) = ty else {
        return None;
    };
    path.path.get_ident()
}

fn walk<'a>(
    items: &'a [Item],
    modules: &mut Vec<Module<'a>>,
    functions: &mut Vec<ScopedFunction<'a>>,
) {
    let module = modules.len();
    modules.push(Module {
        items,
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
                for child in &implementation.items {
                    let ImplItem::Fn(method) = child else {
                        continue;
                    };
                    if let Some(owner) = impl_owner {
                        modules[module].methods.push((owner, method));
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
                    walk(items, modules, functions);
                }
            }
            _ => {}
        }
    }
}

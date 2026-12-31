use super::conditional::conditional;
use super::module_attributes::{cfg_test, product_item};
use super::{imports, libtest, macros, Parsed};
use syn::visit::Visit;

pub(in super::super) fn project(syntax: &syn::File) -> Parsed {
    let mut parsed = Parsed {
        test_only: syntax.attrs.iter().any(cfg_test),
        conditional: conditional(&syntax.attrs),
        has_product_code: syntax.items.iter().any(product_item),
        directories: vec![Default::default()],
        ..Parsed::default()
    };
    parsed.glob = imports::globs(syntax.items.iter(), &mut parsed.embed_scope);
    parsed.visit_file(syntax);
    libtest::record_names(&mut parsed, syntax);
    macros::check_shadowing(&mut parsed);
    parsed.finish_names();
    parsed
}

// An unknown replacement must erase any specialization from an earlier hop.
#[derive(Clone, Copy)]
pub(in super::super) enum AliasArgument<T> {
    Forward,
    Replace(Option<T>),
}

impl Parsed {
    pub(super) fn visit_item_scoped(&mut self, item: &syn::Item) {
        use syn::ext::IdentExt;
        self.record_declaration(item);
        let enclosing = std::mem::take(&mut self.generic_types);
        let locals = std::mem::take(&mut self.locals);
        let prev_self = std::mem::take(&mut self.self_ty);
        if let syn::Item::Impl(block) = item {
            if let syn::Type::Path(owner) = block.self_ty.as_ref() {
                if owner.qself.is_none() && !owner.path.segments.is_empty() {
                    let segments = owner
                        .path
                        .segments
                        .iter()
                        .map(|s| s.ident.unraw().to_string())
                        .collect();
                    self.self_ty = Some((self.block, owner.path.leading_colon.is_some(), segments));
                }
            }
        }
        self.add_generic_types(super::generics::item_generics(item));
        self.record_item_dependencies(item);
        self.visit_gated(item);
        self.self_ty = prev_self;
        self.generic_types = enclosing;
        self.locals = locals;
    }

    pub(super) fn record_item_dependencies(&mut self, item: &syn::Item) {
        match item {
            syn::Item::Impl(syn::ItemImpl {
                trait_: Some((path, _)),
                ..
            }) => {
                self.has_trait_impl = true;
                self.record_path(path, None);
            }
            syn::Item::Impl(block) if block.trait_.is_none() => {
                self.record_inherent_impl(block);
            }
            syn::Item::Type(alias) => {
                use syn::ext::IdentExt;
                if let syn::Type::Path(ty) = alias.ty.as_ref() {
                    if ty.qself.is_none() && !self.is_generic_start(&ty.path) {
                        self.type_aliases.push((
                            alias.ident.unraw().to_string(),
                            self.owner_path(ty),
                            self.alias_argument(alias, ty),
                        ));
                    }
                }
            }
            syn::Item::Verbatim(tokens) => self.unexpanded.tokens(tokens.clone(), self.spot()),
            _ => {}
        }
    }

    fn record_inherent_impl(&mut self, block: &syn::ItemImpl) {
        use syn::ext::IdentExt;
        let syn::Type::Path(owner) = block.self_ty.as_ref() else {
            return;
        };
        if owner.qself.is_some() || owner.path.segments.is_empty() {
            return;
        }
        let members: Vec<String> = block
            .items
            .iter()
            .filter_map(|item| {
                let (vis, ident) = match item {
                    syn::ImplItem::Fn(i) => (&i.vis, &i.sig.ident),
                    syn::ImplItem::Const(i) => (&i.vis, &i.ident),
                    syn::ImplItem::Type(i) => (&i.vis, &i.ident),
                    _ => return None,
                };
                (!matches!(vis, syn::Visibility::Inherited)).then(|| ident.unraw().to_string())
            })
            .collect();
        if members.is_empty() {
            return;
        }
        self.inherent_impls
            .push((self.owner_path(owner), members, self.specialization(owner)));
    }

    fn alias_argument(
        &self,
        alias: &syn::ItemType,
        owner: &syn::TypePath,
    ) -> AliasArgument<String> {
        if owner
            .path
            .segments
            .last()
            .is_some_and(|s| s.arguments.is_none())
        {
            return AliasArgument::Forward;
        }
        // We track one argument. With several parameters even a bare name
        // may refer to a different position, including a defaulted one.
        if alias.generics.params.len() == 1 {
            if let Some(syn::GenericParam::Type(param)) = alias.generics.params.first() {
                if Self::single_argument(owner).is_some_and(|arg| arg == &param.ident) {
                    return AliasArgument::Forward;
                }
            }
        }
        AliasArgument::Replace(self.specialization(owner))
    }

    fn single_argument(owner: &syn::TypePath) -> Option<&syn::Ident> {
        let syn::PathArguments::AngleBracketed(args) = &owner.path.segments.last()?.arguments
        else {
            return None;
        };
        let syn::GenericArgument::Type(syn::Type::Path(arg)) = args.args.first()? else {
            return None;
        };
        if args.args.len() != 1 || arg.qself.is_some() {
            return None;
        }
        arg.path.get_ident()
    }

    // A bare const parameter also parses as a type path. Neither kind of
    // parameter identifies a fixed specialization.
    fn specialization(&self, owner: &syn::TypePath) -> Option<String> {
        use syn::ext::IdentExt;
        if self.block.is_some() {
            return None;
        }
        let name = Self::single_argument(owner)?.unraw().to_string();
        (!self.generic_types.contains(&name) && !self.locals.contains(&name)).then_some(name)
    }

    fn owner_path(&self, owner: &syn::TypePath) -> super::ScopedPath {
        use syn::ext::IdentExt;
        super::ScopedPath {
            block: self.block,
            scope: self.scope.clone(),
            absolute: owner.path.leading_colon.is_some(),
            import: Some(false),
            use_line: None,
            macro_call: false,
            segments: owner
                .path
                .segments
                .iter()
                .map(|s| s.ident.unraw().to_string())
                .collect(),
        }
    }
}

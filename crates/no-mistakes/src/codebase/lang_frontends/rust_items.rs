use syn::ext::IdentExt;
use syn::visit::Visit;
#[path = "rust_item_uses.rs"]
mod uses;
use syn::{Ident, ImplItem, Item, TraitItem, Type, Visibility};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Items {
    pub definitions: Vec<Definition>,
    pub uses: Vec<Usage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Definition {
    pub name: String,
    pub owner: Option<String>,
    pub module: Option<String>,
    pub line: u32,
    pub receiver: bool,
    pub trait_member: bool,
    pub kind: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Usage {
    pub name: String,
    pub line: u32,
    pub form: Form,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Form {
    Path(Option<String>),
    Method(Option<String>),
    Implementation(String),
}

fn name(id: &Ident) -> String {
    id.unraw().to_string()
}

fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Reference(r) => type_name(&r.elem),
        Type::Path(p) => Some(name(&p.path.segments.last()?.ident)),
        _ => None,
    }
}

fn public(vis: &Visibility) -> bool {
    !matches!(vis, Visibility::Inherited)
}

impl Items {
    fn record(&mut self, id: &Ident, form: Form) {
        self.uses.push(Usage {
            name: name(id),
            line: id.span().start().line as u32,
            form,
        });
    }

    fn define(
        &mut self,
        id: &Ident,
        owner: Option<&str>,
        receiver: bool,
        trait_member: bool,
        kind: &'static str,
    ) {
        self.definitions.push(Definition {
            name: name(id),
            owner: owner.map(str::to_owned),
            module: None,
            line: id.span().start().line as u32,
            receiver,
            trait_member,
            kind,
        });
    }

    pub fn collect(file: &syn::File) -> Self {
        let mut items = Self::default();
        items.declarations(&file.items);
        uses::Collector::new(&mut items).visit_file(file);
        items
    }

    fn declarations(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Struct(i) if public(&i.vis) => {
                    self.define(&i.ident, None, false, false, "struct");
                }
                Item::Enum(i) if public(&i.vis) => {
                    self.define(&i.ident, None, false, false, "enum");
                }
                Item::Static(i) if public(&i.vis) => {
                    self.define(&i.ident, None, false, false, "var");
                }
                Item::Mod(m) => {
                    if public(&m.vis) {
                        self.define(&m.ident, None, false, false, "module");
                    }
                    if let Some((_, nested)) = &m.content {
                        let start = self.definitions.len();
                        self.declarations(nested);
                        for def in &mut self.definitions[start..] {
                            def.module.get_or_insert_with(|| name(&m.ident));
                        }
                    }
                }
                Item::Fn(f) if public(&f.vis) => {
                    self.define(&f.sig.ident, None, false, false, "function");
                }
                Item::Const(c) if public(&c.vis) => {
                    self.define(&c.ident, None, false, false, "const");
                }
                Item::Type(t) if public(&t.vis) => {
                    self.define(&t.ident, None, false, false, "type");
                }
                Item::Trait(t) if public(&t.vis) => {
                    self.define(&t.ident, None, false, false, "interface");
                    let owner = name(&t.ident);
                    for member in &t.items {
                        match member {
                            TraitItem::Fn(f) => self.define(
                                &f.sig.ident,
                                Some(&owner),
                                f.sig.receiver().is_some(),
                                true,
                                "function",
                            ),
                            TraitItem::Const(c) => {
                                self.define(&c.ident, Some(&owner), false, true, "const");
                            }
                            TraitItem::Type(t) => {
                                self.define(&t.ident, Some(&owner), false, true, "type");
                            }
                            _ => {}
                        }
                    }
                }
                Item::Impl(i) if i.trait_.is_none() => {
                    let Some(owner) = type_name(&i.self_ty) else {
                        continue;
                    };
                    for member in &i.items {
                        match member {
                            ImplItem::Fn(f) if public(&f.vis) => self.define(
                                &f.sig.ident,
                                Some(&owner),
                                f.sig.receiver().is_some(),
                                false,
                                "function",
                            ),
                            ImplItem::Const(c) if public(&c.vis) => {
                                self.define(&c.ident, Some(&owner), false, false, "const");
                            }
                            ImplItem::Type(t) if public(&t.vis) => {
                                self.define(&t.ident, Some(&owner), false, false, "type");
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

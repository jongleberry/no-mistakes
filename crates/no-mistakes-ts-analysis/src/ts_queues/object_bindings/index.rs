use super::ObjectBinding;
use oxc_ast::ast::Expression;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};

type BindingsByName<'a> = FxHashMap<&'a str, Vec<ObjectBinding<'a>>>;

#[derive(Default)]
pub struct ObjectBindings<'a> {
    by_name: OnceCell<BindingsByName<'a>>,
    declarations: RefCell<Vec<ObjectBinding<'a>>>,
    mutated_roots: RefCell<Vec<(&'a str, u32)>>,
    mutated_bindings: OnceCell<FxHashSet<u32>>,
}

impl<'a> ObjectBindings<'a> {
    pub fn lookup(&self, name: &str, at: u32) -> Option<&ObjectBinding<'a>> {
        let binding = ObjectBinding::in_scope(self.named(name), name, at)?;
        (at >= binding.visible_from).then_some(binding)
    }

    pub fn is_mutated(&self, resolve_at: u32) -> bool {
        self.mutated_bindings
            .get_or_init(|| {
                let mut mutated = FxHashSet::default();
                for (name, at) in self.mutated_roots.take() {
                    let mut current = self.lookup(name, at);
                    let mut hops = 0u8;
                    while let Some(binding) = current {
                        if !mutated.insert(binding.resolve_at) || hops >= 16 {
                            break;
                        }
                        hops += 1;
                        current = binding
                            .init
                            .and_then(|init| match init.get_inner_expression() {
                                Expression::Identifier(id) => {
                                    self.lookup(id.name.as_str(), binding.resolve_at)
                                }
                                _ => None,
                            });
                    }
                }
                mutated
            })
            .contains(&resolve_at)
    }

    pub fn named(&self, name: &str) -> &[ObjectBinding<'a>] {
        self.by_name
            .get_or_init(|| {
                let mut by_name = BindingsByName::default();
                for binding in self.declarations.take() {
                    by_name.entry(binding.name).or_default().push(binding);
                }
                by_name
            })
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn is_indexed(&self) -> bool {
        self.by_name.get().is_some()
    }

    pub(super) fn insert(&mut self, binding: ObjectBinding<'a>) {
        self.declarations.get_mut().push(binding);
    }

    pub(super) fn record_mutated_root(&mut self, name: &'a str, at: u32) {
        self.mutated_roots.get_mut().push((name, at));
    }
}

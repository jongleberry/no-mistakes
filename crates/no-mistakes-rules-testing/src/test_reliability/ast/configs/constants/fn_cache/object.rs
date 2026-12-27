use super::super::super::super::ConfigProperty;
use super::super::types::ObjectExprSafety;
use super::{bump, FnCache};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{ObjectExpression, ObjectMethodKind, ObjectPropertyKind};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;

impl<'ast> FnCache<'ast> {
    pub(in super::super::super) fn lookup_entry_property(
        &self,
        entries: &'ast [ObjectPropertyKind<'ast>],
        name: &str,
    ) -> Option<ConfigProperty<'ast>> {
        let key = (entries.as_ptr().addr(), entries.len());
        if !self.entries_props.borrow().contains_key(&key) {
            let mut map = FxHashMap::default();
            for prop in entries {
                bump(&self.config_entry_prop_visits);
                let entry = match prop {
                    ObjectPropertyKind::ObjectProperty(p) => Some((&p.key, Some(&p.value))),
                    ObjectPropertyKind::MethodProperty(p) => Some((&p.key, None)),
                    ObjectPropertyKind::SpreadProperty(_) => None,
                };
                if let Some((k, value)) = entry {
                    if let Some(name) = property_key_name(k) {
                        map.insert(
                            name.into_owned(),
                            ConfigProperty {
                                key_span: k.span(),
                                value,
                            },
                        );
                    }
                }
            }
            self.entries_props.borrow_mut().insert(key, map);
        }
        self.entries_props
            .borrow()
            .get(&key)
            .and_then(|map| map.get(name).copied())
    }

    pub(in super::super::super) fn object_expr_safety(
        &self,
        obj: &ObjectExpression<'_>,
    ) -> ObjectExprSafety {
        let addr = std::ptr::from_ref(obj).addr();
        if let Some(&cached) = self.object_expr_safety.borrow().get(&addr) {
            return cached;
        }
        let (mut safe_wrapper, mut plain_literal) = (true, true);
        for entry in &obj.properties {
            self.record_assign_source_prop_visit();
            match entry {
                ObjectPropertyKind::ObjectProperty(prop) => match property_key_name(&prop.key) {
                    Some(k) if k == "__proto__" => {
                        (safe_wrapper, plain_literal) = (false, false);
                        break;
                    }
                    Some(_) => {}
                    None => plain_literal = false,
                },
                ObjectPropertyKind::MethodProperty(m) => {
                    plain_literal = false;
                    if m.kind != ObjectMethodKind::Method {
                        safe_wrapper = false;
                        break;
                    }
                }
                ObjectPropertyKind::SpreadProperty(_) => plain_literal = false,
            }
        }
        let safety = ObjectExprSafety {
            safe_wrapper,
            plain_literal,
        };
        self.object_expr_safety.borrow_mut().insert(addr, safety);
        safety
    }
}

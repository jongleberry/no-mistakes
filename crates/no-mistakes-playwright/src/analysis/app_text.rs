pub use crate::analysis::types::SelectorRef;
pub use crate::facts::text::{normalize_locator_text, AppTextKind, AppTextTarget};
use crate::selectors::scoped_defaults::ScopedStaticIdentifierDefault;
use controls::{is_labelable, ControlTextTarget, PendingLabel};
use jsx::{aria_bool_attr, bool_attr, selector_refs, string_attr};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

mod controls;
mod elements;
mod extract;
mod finish;
mod jsx;
mod jsx_text;
mod roles;
mod visit;
mod visit_attrs;
mod visit_helpers;
use crate::facts::paths::relative_string;
use elements::jsx_element_name;
pub use extract::{extract_app_text_targets, extract_app_text_targets_from_program};
use jsx_text::{descendant_texts, direct_child_texts};
use roles::element_role;

#[derive(Clone, Debug)]
pub struct AppTextOptions<'a> {
    pub selector_attributes: &'a [String],
    pub component_selector_attributes: &'a BTreeMap<String, String>,
    pub html_ids: bool,
}

struct AppTextVisitor<'a> {
    root: &'a Path,
    path: &'a Path,
    source: &'a str,
    settings: &'a AppTextOptions<'a>,
    scoped_static_identifier_defaults: &'a [ScopedStaticIdentifierDefault],
    targets: Vec<AppTextTarget>,
    controls_by_id: HashMap<String, ControlTextTarget>,
    pending_labels: Vec<PendingLabel>,
    texts_by_id: HashMap<String, Vec<String>>,
    hidden_depth: usize,
}

impl AppTextVisitor<'_> {
    fn string_attr(
        &self,
        opening: &oxc_ast::ast::JSXOpeningElement<'_>,
        name: &str,
    ) -> Option<String> {
        string_attr(
            opening,
            name,
            self.source,
            self.scoped_static_identifier_defaults,
        )
    }

    fn element_is_hidden(&self, opening: &oxc_ast::ast::JSXOpeningElement<'_>) -> bool {
        bool_attr(opening, "hidden").unwrap_or(false)
            || aria_bool_attr(opening, "aria-hidden").unwrap_or(false)
    }

    fn push(
        &mut self,
        kind: AppTextKind,
        role: Option<String>,
        text: String,
        selector_refs: &[SelectorRef],
    ) {
        self.targets.push(AppTextTarget {
            file: self.path.to_path_buf(),
            app_file: Arc::new(relative_string(self.root, self.path)),
            kind,
            role,
            text,
            hidden: self.hidden_depth > 0,
            selector_refs: selector_refs.to_vec(),
        });
    }

    fn nested_label_control(
        &self,
        children: &[oxc_ast::ast::JSXChild<'_>],
        inherited_hidden: bool,
    ) -> Option<ControlTextTarget> {
        for child in children {
            match child {
                oxc_ast::ast::JSXChild::Element(element) => {
                    let tag = jsx_element_name(&element.opening_element.name);
                    let hidden =
                        inherited_hidden || self.element_is_hidden(&element.opening_element);
                    if is_labelable(
                        &element.opening_element,
                        tag,
                        self.source,
                        self.scoped_static_identifier_defaults,
                    ) {
                        return Some(ControlTextTarget {
                            role: element_role(
                                &element.opening_element,
                                tag,
                                self.source,
                                self.scoped_static_identifier_defaults,
                            ),
                            hidden,
                            labelable: true,
                            selector_refs: selector_refs(
                                &element.opening_element,
                                self.source,
                                self.settings,
                                self.scoped_static_identifier_defaults,
                            ),
                        });
                    }
                    if let Some(control) = self.nested_label_control(&element.children, hidden) {
                        return Some(control);
                    }
                }
                oxc_ast::ast::JSXChild::Fragment(fragment) => {
                    if let Some(control) =
                        self.nested_label_control(&fragment.children, inherited_hidden)
                    {
                        return Some(control);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;

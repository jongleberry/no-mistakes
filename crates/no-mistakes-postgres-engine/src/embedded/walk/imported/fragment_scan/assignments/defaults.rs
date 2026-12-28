//! Fragment sources in defaults of destructuring assignment targets.

use super::Scan;
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty};
use oxc_span::GetSpan;

impl Scan<'_, '_> {
    pub(super) fn note_defaulted(&mut self, target: &AssignmentTarget<'_>) {
        let mut entries = Vec::new();
        self.collect_defaulted(target, &mut entries);
        self.entries.extend(entries);
    }

    fn collect_defaulted(
        &mut self,
        target: &AssignmentTarget<'_>,
        entries: &mut Vec<(String, u32)>,
    ) {
        match target {
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(property) => {
                            if let Some(init) = &property.init {
                                self.note_default(property.binding.name.as_str(), init, entries);
                            }
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                            self.collect_maybe_default(&property.binding, entries);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.collect_defaulted(&rest.target, entries);
                }
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for element in array
                    .elements
                    .iter()
                    .filter_map(|element| element.as_assignment_target_maybe_default())
                {
                    self.collect_maybe_default(element, entries);
                }
                if let Some(rest) = &array.rest {
                    self.collect_defaulted(&rest.target, entries);
                }
            }
            _ => {}
        }
    }

    fn collect_maybe_default(
        &mut self,
        target: &AssignmentTargetMaybeDefault<'_>,
        entries: &mut Vec<(String, u32)>,
    ) {
        if let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) = target {
            if super::may_be_fragment(self.visitor, &default.init) {
                let line =
                    byte_offset_to_line(self.visitor.source, default.init.span().start as usize)
                        as u32;
                for_each_assigned_name(&default.binding, &mut |name| {
                    if !self.shadowed(name) {
                        entries.push((name.to_string(), line));
                    }
                });
            }
            self.collect_defaulted(&default.binding, entries);
        } else if let Some(target) = target.as_assignment_target() {
            self.collect_defaulted(target, entries);
        }
    }

    fn note_default(
        &mut self,
        name: &str,
        init: &oxc_ast::ast::Expression<'_>,
        entries: &mut Vec<(String, u32)>,
    ) {
        if super::may_be_fragment(self.visitor, init) && !self.shadowed(name) {
            let line = byte_offset_to_line(self.visitor.source, init.span().start as usize) as u32;
            entries.push((name.to_string(), line));
        }
    }
}

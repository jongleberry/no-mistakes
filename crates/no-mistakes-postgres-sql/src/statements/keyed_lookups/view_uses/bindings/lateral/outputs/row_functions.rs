use super::OutputUses;
use crate::idents::object_name_identity;
use crate::statements::keyed_lookups::{
    builtins, function_clauses,
    query::outputs::{self, wildcard_owners::WildcardOwners},
    view_uses::embedding,
};
use sqlparser::ast::Function;

impl OutputUses {
    pub(in super::super) fn include_row_function(
        &mut self,
        function: &Function,
        current: &WildcardOwners,
        nested: bool,
    ) {
        if nested {
            self.include_nested_aggregate(function, current);
            return;
        }
        if self.active.is_none() && self.active_sort.is_none() && self.active_grouping.is_none() {
            return;
        }
        let identity = object_name_identity(&function.name);
        let name = identity.strip_prefix("pg_catalog.").unwrap_or(&identity);
        let set_returning = builtins::catalog_set_returning_name(name);
        let eager = function_clauses::is_eager(function);
        let scalar = outputs::known_scalar(function) || embedding::whole_row(function).is_some();
        let may_return_set = set_returning || (!scalar && !eager);
        if let Some(grouping) = &mut self.active_grouping {
            grouping.affects_rows |= may_return_set;
        }
        if let Some(sort) = &mut self.active_sort {
            sort.uses_grouping |= (eager || function.over.is_some())
                && function_clauses::belongs_to_current_select(function, current);
            sort.affects_rows |= set_returning
                || (function.over.is_none()
                    && if eager {
                        sort.may_create_group
                    } else {
                        !scalar
                    });
        }
        if let Some((pointer, _, _)) = self.active {
            if (eager || (!set_returning && function_clauses::could_be_custom_aggregate(function)))
                && function_clauses::belongs_to_current_select(function, current)
            {
                self.aggregate_outputs.insert(pointer);
            }
            if may_return_set {
                self.shared_outputs.insert(pointer);
            }
        }
    }

    fn include_nested_aggregate(&mut self, function: &Function, current: &WildcardOwners) {
        if self.active.is_none() && self.active_sort.is_none() {
            return;
        }
        let name = object_name_identity(&function.name);
        let may_be_custom = || {
            !builtins::catalog_set_returning_name(&name)
                && embedding::whole_row(function).is_none()
                && function_clauses::could_be_custom_aggregate(function)
        };
        if (function_clauses::is_eager(function) || may_be_custom())
            && function_clauses::belongs_to_root_select(function, current)
        {
            if let Some((pointer, _, _)) = self.active {
                self.aggregate_outputs.insert(pointer);
            }
            if let Some(sort) = &mut self.active_sort {
                sort.uses_grouping = true;
            }
        }
    }
}

use super::{named, unqualified, NameFlags, Scan};
use crate::object_naming::policy::{min_words_text, tokens};
use crate::object_naming::scan_name::push;
use no_mistakes_postgres_engine::{CatalogIndexInfo, CatalogObjectRef, CatalogTable};

impl Scan<'_> {
    pub(super) fn table(&mut self, table: &CatalogTable) {
        let compiled = self.compiled;
        let relation = unqualified(&table.name);
        self.consider(named(
            "table",
            &relation,
            CatalogObjectRef::Table(table.name.clone()),
            None,
            NameFlags::table(),
        ));
        if let Some(minimum) = compiled.table_min_words {
            let count = tokens(&relation).len();
            if count < minimum {
                push(
                    &mut self.findings,
                    self.path,
                    CatalogObjectRef::Table(table.name.clone()),
                    &min_words_text(count, minimum, &relation),
                );
            }
        }
        for column in &table.columns {
            self.consider(named(
                "column",
                &column.name,
                CatalogObjectRef::Column {
                    table: table.name.clone(),
                    column: column.name.clone(),
                },
                None,
                NameFlags::tokens(),
            ));
        }
        for index in &table.indexes {
            if (index.constraint_backed || index.primary)
                && !compiled.check_constraint_backed_indexes
            {
                continue;
            }
            self.index(table, &relation, index);
        }
        for trigger in &table.triggers {
            self.consider(named(
                "trigger",
                &trigger.name,
                CatalogObjectRef::Trigger {
                    table: table.name.clone(),
                    trigger: trigger.name.clone(),
                },
                Some(relation.as_str()),
                NameFlags::tokens(),
            ));
        }
    }

    fn index(&mut self, table: &CatalogTable, relation: &str, index: &CatalogIndexInfo) {
        let compiled = self.compiled;
        let kind = if index.unique && compiled.patterns.contains_key("uniqueIndex") {
            "uniqueIndex"
        } else {
            "index"
        };
        self.consider(named(
            kind,
            &index.name,
            CatalogObjectRef::Index {
                table: table.name.clone(),
                index: index.name.clone(),
            },
            Some(relation),
            NameFlags::tokens(),
        ));
    }
}

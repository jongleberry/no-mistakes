use crate::catalog::{CatalogIndexInfo, CatalogIndexKey, CatalogTable};
use no_mistakes_postgres_sql::order::{
    canonical_order_keys, order_by_ascending, CanonicalOrderKey,
};
use sqlparser::ast::{
    Expr, Ident, ObjectName, ObjectNamePart, OrderBy, OrderByExpr, OrderByKind, OrderByOptions,
    OrderBySort,
};

#[test]
fn order_by_ascending_maps_sqlparser_sort_variants() {
    assert_eq!(
        order_by_ascending(&OrderByOptions {
            sort: Some(OrderBySort::Asc),
            nulls_first: None,
        }),
        Some(true)
    );
    assert_eq!(
        order_by_ascending(&OrderByOptions {
            sort: Some(OrderBySort::Desc),
            nulls_first: None,
        }),
        Some(false)
    );
    assert_eq!(
        order_by_ascending(&OrderByOptions {
            sort: None,
            nulls_first: None,
        }),
        None
    );
    assert_eq!(
        order_by_ascending(&OrderByOptions {
            sort: Some(OrderBySort::Using(ObjectName(vec![
                ObjectNamePart::Identifier(Ident::new("<")),
            ]))),
            nulls_first: None,
        }),
        None
    );
}

#[test]
fn canonical_order_keys_reject_using_operators() {
    let omitted = OrderBy {
        kind: OrderByKind::Expressions(vec![OrderByExpr {
            expr: Expr::Identifier(Ident::new("id")),
            options: OrderByOptions {
                sort: None,
                nulls_first: None,
            },
            with_fill: None,
        }]),
        interpolate: None,
    };
    assert_eq!(
        canonical_order_keys(&omitted),
        Some(vec![CanonicalOrderKey {
            expression: "id".into(),
            ascending: true,
            nulls_first: false,
        }])
    );
    let using = OrderBy {
        kind: OrderByKind::Expressions(vec![OrderByExpr {
            expr: Expr::Identifier(Ident::new("id")),
            options: OrderByOptions {
                sort: Some(OrderBySort::Using(ObjectName(vec![
                    ObjectNamePart::Identifier(Ident::new(">")),
                ]))),
                nulls_first: Some(false),
            },
            with_fill: None,
        }]),
        interpolate: None,
    };
    assert_eq!(canonical_order_keys(&using), None);
}

pub(super) fn assert_account_indexes(accounts: &CatalogTable) {
    assert_eq!(
        accounts.indexes,
        vec![
            index(IndexExpect {
                name: "accounts_active_idx",
                unique: false,
                primary: false,
                constraint_backed: false,
                access_method: "btree",
                predicate: Some("is_active"),
                column: "is_active",
                definition: "CREATE INDEX accounts_active_idx ON accounts USING btree (is_active) WHERE is_active",
            }),
            index(IndexExpect {
                name: "accounts_display_name_hash",
                unique: true,
                primary: false,
                constraint_backed: false,
                access_method: "hash",
                predicate: None,
                column: "display_name",
                definition: "CREATE UNIQUE INDEX accounts_display_name_hash ON accounts USING hash (display_name)",
            }),
            index(IndexExpect {
                name: "accounts_pkey",
                unique: true,
                primary: true,
                constraint_backed: true,
                access_method: "btree",
                predicate: None,
                column: "id",
                definition: "CREATE UNIQUE INDEX accounts_pkey ON accounts USING btree (id)",
            }),
        ]
    );
}

struct IndexExpect<'a> {
    name: &'a str,
    unique: bool,
    primary: bool,
    constraint_backed: bool,
    access_method: &'a str,
    predicate: Option<&'a str>,
    column: &'a str,
    definition: &'a str,
}

fn index(expect: IndexExpect<'_>) -> CatalogIndexInfo {
    CatalogIndexInfo {
        state_unobserved: false,
        migration_lookup_proof: false,
        static_uniqueness: false,
        attached_partition: None,
        immediate: true,
        valid: true,
        ready: true,
        live: true,
        name: expect.name.to_string(),
        unique: expect.unique,
        primary: expect.primary,
        constraint_backed: expect.constraint_backed,
        access_method: expect.access_method.to_string(),
        keys: vec![CatalogIndexKey {
            expression_ast: None,
            lookup_collation: Some(true),
            lookup_ordering: expect.access_method == "btree",
            ordering_supported: expect.access_method == "btree",
            collation: None,
            opclass: None,
            column: Some(expect.column.to_string()),
            expression: expect.column.to_string(),
        }],
        predicate: expect.predicate.map(str::to_string),
        predicate_terms: expect
            .predicate
            .map(|p| vec![no_mistakes_postgres_sql::parse_postgres_expression(p).unwrap()]),
        definition: expect.definition.to_string(),
    }
}

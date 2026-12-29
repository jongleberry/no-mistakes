use super::expressions::{relation_argument, DroppedNames};
use crate::migration::extract_migration_facts;
use crate::parse::{parse_postgres_expression, parse_postgres_sql};
use crate::schema_state::{
    SchemaCheckConstraint, SchemaColumn, SchemaCoverageCategory as Cat, SchemaIndex,
    SchemaProvenance, SchemaRelation, SchemaState,
};
use sqlparser::ast::{Expr, Statement};

fn dropped(names: &[(&str, &str)]) -> DroppedNames {
    names
        .iter()
        .map(|(schema, name)| ((*schema).into(), (*name).into()))
        .collect()
}

fn sample_provenance() -> SchemaProvenance {
    SchemaProvenance::new("01.sql", 1)
}

fn sample_relation() -> SchemaRelation {
    let facts = extract_migration_facts("CREATE TABLE public.items (id integer);");
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    state.relation("public", "items").unwrap().clone()
}

#[test]
fn dropped_names_tracks_qualified_bare_and_empty_paths() {
    let names = dropped(&[("app", "orders")]);
    assert!(names.contains_qualified(&("app".into(), "orders".into())));
    assert!(!names.contains_qualified(&("public".into(), "orders".into())));
    assert!(names.contains(&["orders".into()]));
    assert!(names.contains(&["db".into(), "app".into(), "orders".into()]));
    assert!(!names.contains(&[]));
}

#[test]
fn affects_and_affects_default_inspect_casts_typed_strings_and_regclass() {
    let names = dropped(&[("app", "status_enum"), ("public", "users_id_seq")]);
    assert!(names.affects(&parse_postgres_expression("status_enum 'active'").unwrap()));
    assert!(names.affects(&parse_postgres_expression("'users_id_seq'::regclass").unwrap()));
    assert!(
        names.affects(&parse_postgres_expression("'users_id_seq'::pg_catalog.regclass").unwrap())
    );
    assert!(names.affects(&parse_postgres_expression("16385::regclass").unwrap()));
    assert!(names.affects(&parse_postgres_expression("lower('x')::regclass").unwrap()));
    assert!(!names.affects(&parse_postgres_expression("NULL::regclass").unwrap()));
    assert!(!names.affects(&parse_postgres_expression("'x'::text").unwrap()));
    assert!(names.affects(&parse_postgres_expression("'{}'::app.status_enum[]").unwrap()));
    assert!(
        names.affects(&parse_postgres_expression("pg_catalog.regclass('users_id_seq')").unwrap())
    );
    assert!(names.affects(&parse_postgres_expression("pg_table_size('users_id_seq')").unwrap()));
    assert!(names.affects_default(
        &parse_postgres_expression("'users_id_seq'").unwrap(),
        "pg_catalog.regclass"
    ));
    assert!(!names.affects_default(
        &parse_postgres_expression("lower('users_id_seq')").unwrap(),
        "pg_catalog.regclass"
    ));
    assert!(!names.affects_default(
        &parse_postgres_expression("'users_id_seq'").unwrap(),
        "text"
    ));
}

#[test]
fn relation_argument_handles_regclass_sizes_and_invalid_arg_shapes() {
    let extract = |sql: &str| -> bool {
        let Expr::Function(func) = parse_postgres_expression(sql).unwrap() else {
            panic!("expected function expr: {sql}");
        };
        relation_argument(&func).is_some()
    };
    assert!(extract("nextval('s')"));
    assert!(extract("pg_catalog.regclass('t')"));
    assert!(!extract("pg_catalog.regclass()"));
    assert!(!extract("pg_catalog.regclass('t', 1)"));
    assert!(extract("pg_indexes_size('t')"));
    assert!(!extract("app.pg_table_size('t')"));
    assert!(!extract("unknown_fn('t')"));
    let Expr::Function(wild) = parse_postgres_expression("nextval(*)").unwrap() else {
        panic!("expected function");
    };
    assert!(relation_argument(&wild).is_none());
    let Expr::Function(named) = parse_postgres_expression("pg_catalog.regclass(a => 't')").unwrap()
    else {
        panic!("expected function");
    };
    assert!(relation_argument(&named).is_none());
    assert!(!extract("nextval('s' ORDER BY 1)"));
    let mut no_args = named;
    no_args.args = sqlparser::ast::FunctionArguments::None;
    assert!(relation_argument(&no_args).is_none());
}

#[test]
fn invalidate_relation_marks_generated_constraints_and_indexes_unknown() {
    let names = dropped(&[("public", "seq_a")]);
    let prov = sample_provenance();
    let mut rel = sample_relation();
    rel.columns.push(SchemaColumn {
        statement_step: None,
        name: "gen".into(),
        data_type: "bigint".into(),
        catalog_array: None,
        collation: None,
        catalog_text: false,
        catalog_builtin: false,
        row_type: None,
        nullable: true,
        local_not_null: false,
        not_null_no_inherit: false,
        not_null_name: None,
        enum_type: None,
        domain_type: None,
        generated_domain_casts: Default::default(),
        last_binding_change: None,
        type_uncertainty: None,
        default_expression: None,
        default_ast: None,
        default_domain_casts: Default::default(),
        default_provenance: None,
        default_sequence: None,
        generated: Some(crate::schema_state::SchemaGeneratedKind::Stored),
        generated_expression: Some("currval('seq_a')".into()),
        generated_ast: parse_postgres_expression("currval('seq_a')").map(Box::new),
        generated_provenance: Some(prov.clone()),
        local: true,
        inheritance_count: 0,
        identity: None,
        comment: None,
        comment_provenance: None,
        comment_removed_at: None,
        possibly_displaced: false,
        copied_from_gap: false,
        comment_uncertain: None,
        provenance: prov.clone(),
    });
    rel.check_constraints.insert(
        "c1".into(),
        SchemaCheckConstraint {
            possibly_dropped: false,
            catalog_first: false,
            name: "c1".into(),
            definition: "CHECK (pg_table_size('seq_a') > 0)".into(),
            expression: parse_postgres_expression("pg_table_size('seq_a') > 0").map(Box::new),
            no_inherit: false,
            local: true,
            inheritance_count: 0,
            validated: true,
            provenance: prov.clone(),
            expression_provenance: None,
            domain_casts: Default::default(),
        },
    );
    let Statement::CreateIndex(idx_ast) = parse_postgres_sql(
        "CREATE INDEX idx ON public.items (id) WHERE pg_total_relation_size('seq_a') > 0",
    )
    .unwrap()
    .into_iter()
    .next()
    .unwrap() else {
        panic!("expected CreateIndex");
    };
    rel.indexes.insert(
        "idx".into(),
        SchemaIndex {
            domain_casts: Default::default(),
            needs_explicit_validation: false,
            name_uncertain: false,
            catalog_numeric_aliases: Default::default(),
            creation_order: 1,
            name: "idx".into(),
            access_method: "btree".into(),
            unique: false,
            primary: false,
            constraint_backed: false,
            immediate: true,
            keys: Vec::new(),
            include_columns: Vec::new(),
            predicate: Some("pg_total_relation_size('seq_a') > 0".into()),
            definition: String::new(),
            ast: Some(Box::new(idx_ast)),
            partition_of: None,
            attachment_unknown: false,
            comment: None,
            comment_provenance: None,
            renamed_at: None,
            invalidated_at: None,
            proven: true,
            provenance: prov.clone(),
        },
    );
    names.invalidate_relation(&mut rel, "dropped seq_a", &prov);
    assert!(!rel.coverage.category(Cat::Columns).is_proven());
    assert!(!rel.coverage.category(Cat::Constraints).is_proven());
    assert!(!rel.coverage.category(Cat::Indexes).is_proven());
    rel.mark_unknown(
        Cat::Indexes,
        "later change",
        &SchemaProvenance::new("02.sql", 3),
    );
    assert_eq!(rel.indexes["idx"].invalidated_at.as_deref(), Some(&prov));
}

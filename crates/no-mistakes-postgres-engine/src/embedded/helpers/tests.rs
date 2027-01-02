use super::sentinel::{self, MARK};
use super::split::{compose, coordinate, origin_at, plain, split, Marker};
use super::unpublish::unpublish;
use super::{HelperSummary, ImportedSite, SiteArg};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::{
    extract_embedded_sql_from_source, publish_placeholders_with_positions, EmbeddedSqlFileFacts,
    EmbeddedSqlKind, EmbeddedSqlOptions, INTERNAL_PLACEHOLDER,
};
use std::path::{Path, PathBuf};

#[path = "tests/finalize.rs"]
mod finalize;
#[path = "tests/pending.rs"]
mod pending;
#[path = "tests/summaries.rs"]
mod summaries;
#[path = "tests/variants.rs"]
mod variants;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/helpers")
        .join(name)
}

fn extract(name: &str) -> EmbeddedSqlFileFacts {
    let path = fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
}

fn splits_identifier(text: &str) -> bool {
    sentinel::find_all(text).iter().any(|(range, _)| {
        text[..range.start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    })
}

fn has_identifier_slot_hole(text: &str) -> bool {
    sentinel::find_all(text)
        .iter()
        .any(|(range, _)| sentinel::in_identifier_slot(text, range.start))
}

fn has_value_operand_hole(text: &str) -> bool {
    sentinel::find_all(text)
        .iter()
        .any(|(range, _)| text[..range.start].trim_end().ends_with('='))
}

fn keeps_placeholder(text: &str) -> bool {
    has_value_operand_hole(text) || (splits_identifier(text) && has_identifier_slot_hole(text))
}

fn restore_placeholders(text: &str) -> String {
    let holes = sentinel::find_all(text);
    if holes.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (index, (range, _)) in holes.iter().enumerate() {
        out.push_str(&text[cursor..range.start]);
        out.push_str("sql_placeholder_");
        out.push_str(&(index + 1).to_string());
        cursor = range.end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn caller(sql: String, line: u32) -> RecoveredSql {
    RecoveredSql {
        invocations: Default::default(),
        origins: vec![0; sql.len()],
        sql,
        line,
        positions: Vec::new(),
    }
}

fn splice(
    template: &crate::EmbeddedSqlCall,
    holes: &crate::fx::FxHashMap<usize, Vec<RecoveredSql>>,
) -> Option<crate::EmbeddedSqlCall> {
    super::splice::splice_grouped(
        template,
        holes,
        &Default::default(),
        &crate::fx::FxHashMap::default(),
        crate::MAX_EMBEDDED_SQL_VARIANTS,
    )
}

fn template_call(internal: String) -> crate::EmbeddedSqlCall {
    let (published, positions) = publish_placeholders_with_positions(internal);
    crate::EmbeddedSqlCall {
        line: 9,
        kind: EmbeddedSqlKind::Composed,
        declaration_line: Some(9),
        sql_text: Some(published),
        recovered_placeholder_positions: positions,
        ..Default::default()
    }
}

include!("tests_part1.rs");

include!("tests_part2.rs");

#[test]
fn splice_preserves_poisoned_member_for_variant_and_multi_alternative_calls() {
    let mut holes = crate::fx::FxHashMap::default();
    holes.insert(
        0,
        vec![
            caller("id = 1".to_owned(), 2),
            caller("id = 20".to_owned(), 3),
        ],
    );
    let internal = format!(
        "SELECT id FROM accounts WHERE {} AND tail = {}",
        sentinel::encode(0),
        INTERNAL_PLACEHOLDER.to_owned() + "1"
    );
    let mut multi = template_call(internal.clone());
    multi.poisoned_member = true;
    multi.poisoned_member_position = multi.recovered_placeholder_positions.first().copied();
    let spliced_multi = splice(&multi, &holes).expect("multi splice");
    assert_eq!(spliced_multi.variants.len(), 2);
    assert!(spliced_multi.variants.iter().all(|v| v.poisoned_member));
    for variant in &spliced_multi.variants {
        assert_eq!(
            variant.poisoned_member_position,
            variant.recovered_placeholder_positions.first().copied(),
            "{variant:?}"
        );
    }

    let (sql_text, positions) = publish_placeholders_with_positions(internal);
    let mut with_variant = crate::EmbeddedSqlCall {
        line: 9,
        kind: EmbeddedSqlKind::Dynamic,
        ..Default::default()
    };
    with_variant.variants.push(crate::EmbeddedSqlVariant {
        invocations: Default::default(),
        sql_text,
        sql_source_offsets: Default::default(),
        line: 9,
        sql_source_positions: Vec::new(),
        recovered_placeholder_positions: positions.clone(),
        append_sites: Vec::new(),
        first_append_offset: None,
        lookup_disjoint: false,
        variants_truncated: false,
        poisoned_member: true,
        poisoned_member_position: positions.first().copied(),
        closed_domain: false,
        type_annotation: false,
    });
    let spliced_variant = splice(&with_variant, &holes).expect("variant splice");
    assert_eq!(spliced_variant.variants.len(), 2);
    assert!(spliced_variant.variants.iter().all(|v| v.poisoned_member));
    for variant in &spliced_variant.variants {
        assert_eq!(
            variant.poisoned_member_position,
            variant.recovered_placeholder_positions.first().copied(),
            "{variant:?}"
        );
    }
}

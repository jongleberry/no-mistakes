use super::TypeNormalizer;

#[test]
fn type_normalizer_caches_distinct_qualified_types_once() {
    let mut normalizer = TypeNormalizer::default();
    assert_eq!(normalizer.normalize("integer"), None);
    assert_eq!(normalizer.cache.len(), 0);

    assert_eq!(normalizer.normalize("pg_catalog.int4"), Some("integer"));
    assert_eq!(normalizer.normalize("pg_catalog.int4"), Some("integer"));
    assert_eq!(normalizer.cache.len(), 1);

    assert_eq!(normalizer.normalize("pg_catalog.invalid type name"), None);
    assert_eq!(normalizer.cache.len(), 2);
}

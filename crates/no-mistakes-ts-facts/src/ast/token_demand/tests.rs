use super::*;
use std::sync::Arc;

#[test]
fn declared_demand_keeps_tokens_when_an_earlier_consumer_warms_the_cache() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/duplication/one-line.ts");
    let source: Arc<str> = std::fs::read_to_string(&path).unwrap().into();
    let mut parses = 0;
    with_token_demand(&path, true, || {
        let cache = current_request_parse_cache().unwrap();
        cache
            .with_program_observed(&path, source.clone(), || parses += 1, |_, _| ())
            .unwrap();
        cache
            .with_program_observed(
                &path,
                source,
                || parses += 1,
                |program, _| {
                    assert!(
                        with_cached_tokens(&path, program, |tokens| !tokens.is_empty()).unwrap()
                    );
                },
            )
            .unwrap();
    });
    assert_eq!(parses, 1);
}

#[test]
fn late_token_demand_upgrades_a_warm_cache_once() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/duplication/one-line.ts");
    let source: Arc<str> = std::fs::read_to_string(&path).unwrap().into();
    let mut parses = 0;
    with_request_parse_cache(|| {
        let cache = current_request_parse_cache().unwrap();
        cache
            .with_program_observed(
                &path,
                source.clone(),
                || parses += 1,
                |program, _| {
                    assert!(with_cached_tokens(&path, program, |tokens| tokens.len()).is_none());
                },
            )
            .unwrap();

        with_token_demand(&path, true, || {
            for _ in 0..2 {
                cache
                    .with_program_observed(
                        &path,
                        source.clone(),
                        || parses += 1,
                        |program, _| {
                            let count = with_cached_tokens(&path, program, |tokens| tokens.len());
                            assert!(count.is_some_and(|count| count > 0));
                        },
                    )
                    .unwrap();
            }
        });
        assert_eq!(cache.entry_count(), 1);
    });
    assert_eq!(parses, 2);
}

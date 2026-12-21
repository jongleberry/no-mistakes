use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = no_mistakes::codebase::rules::postgres_held_client::RULE_ID;

#[test]
fn postgres_held_client_bun_redis_json_matches_snapshot() {
    let cases = [
        "client-factories",
        "bun-redis",
        "bun-redis-allow",
        "bun-redis-allow-stale",
        "bun-redis-allow-npm-redis",
    ]
    .map(|case| {
        let root = rules_path(RULE, "fixture", case);
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    let reports = assert_saved_fixture_report("postgres_held_client_bun_redis", &cases, &[], &[]);

    let calls: Vec<_> = reports["client-factories"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["import"].as_str().unwrap())
        .collect();
    assert_eq!(
        calls,
        [
            "cache.get",
            "constructedCache.get",
            "courier.send",
            "importedCache.get",
            "nsCache.get",
        ]
    );

    let main_findings = reports["bun-redis"]["report"]["rules"].as_array().unwrap();
    assert!(
        !main_findings.is_empty(),
        "bun-redis fixture must report Bun.redis and bun RedisClient calls"
    );
    assert!(
        main_findings.iter().all(|f| {
            let src = f["sourceLine"].as_str().unwrap_or("");
            !src.contains("sql")
                && !src.contains("SQL")
                && !src.contains("hash(")
                && !src.contains("Shadowed")
                && !src.contains("shadowed")
                && !src.contains("detached")
                && !src.contains("after:")
        }),
        "counter-cases must stay quiet: {main_findings:#?}"
    );
    assert_eq!(
        reports["bun-redis-allow"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        reports["bun-redis-allow"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let stale = reports["bun-redis-allow-stale"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        stale.iter().any(|f| f["rule"] == "unused-allow-entry"),
        "expected unused-allow-entry when Bun.redis is only called after release: {stale:#?}"
    );
    let npm_redis = reports["bun-redis-allow-npm-redis"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(
        npm_redis.len(),
        2,
        "allowModules: [redis] should exempt npm redis but still report Bun.redis and bun redis: {npm_redis:#?}"
    );
}

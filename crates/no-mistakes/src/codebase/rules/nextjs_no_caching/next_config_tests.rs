use super::extract;
use std::path::Path;

#[test]
fn extract_reports_wrapped_next_config_object() {
    let source = "export default withSentryConfig({\n\
  cacheComponents: true,\n\
  cacheHandlers: {},\n\
})\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 2);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheComponents")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheHandlers")));
}

#[test]
fn extract_reports_identifier_next_config_object() {
    let source = "const nextConfig = {\n\
  cacheComponents: true,\n\
  cacheLife: {},\n\
}\n\
export default nextConfig\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 2);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheComponents")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheLife")));
}

#[test]
fn extract_reports_typed_next_config_object_exports() {
    let source = "export default ({\n\
  cacheComponents: true,\n\
} satisfies NextConfig)\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheComponents")));
}

#[test]
fn extract_reports_wrapped_typed_next_config_object_exports() {
    let source = "export default (({ cacheLife: {} } as NextConfig))\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheLife")));
}

#[test]
fn extract_reports_direct_as_next_config_object_export() {
    let source = "export default { cacheLife: {} } as NextConfig\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheLife")));
}

#[test]
fn extract_reports_direct_satisfies_next_config_object_export() {
    let source = "export default { cacheHandlers: {} } satisfies NextConfig\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheHandlers")));
}

#[test]
fn extract_reports_commonjs_next_config_object() {
    let source = "module.exports = {\n\
  cacheComponents: true,\n\
  experimental: { cacheLife: {} },\n\
}\n";
    let findings = extract(Path::new("next.config.js"), source).unwrap();

    assert_eq!(findings.len(), 2);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheComponents")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheLife")));
}

#[test]
fn extract_reports_wrapped_identifier_next_config_object() {
    let source = "const nextConfig = {\n\
  cacheHandlers: {},\n\
}\n\
export default withSentryConfig(nextConfig)\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cacheHandlers")));
}

use super::{fingerprint, BaselineSite};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::rules::test_no_duplicate_bodies::project_paths::ProjectPaths;
use crate::codebase::rules::{RuleFinding, SuppressedFinding};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::{resolve, v2::NoMistakesConfig};
use no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};
mod coverage;
mod detail;
mod duplicate;
#[doc(hidden)]
pub mod legacy;
mod merged;
mod native;
#[doc(hidden)]
pub mod offsets;
mod owners;
#[doc(hidden)]
pub mod source;
mod view_aliases;
#[doc(hidden)]
pub mod whole_file;
use detail::{site, site_with_sql, SiteInput};
use duplicate::{directive_line_rule, duplicate_identity, duplicate_site, external_file};
use source::{line_at, without_line_directive};
type FindingKey = (String, String, usize, String);
type FindingMeta = (Option<String>, Option<String>);
type SqlDigest = (String, Vec<String>);
type OwnerDigest = (Option<String>, String, Option<Vec<String>>);
#[derive(Default)]
pub struct SqlFingerprints(
    BTreeMap<FindingKey, VecDeque<Option<SqlDigest>>>,
    BTreeMap<FindingKey, Vec<OwnerDigest>>,
    BTreeMap<FindingKey, VecDeque<FindingMeta>>,
    view_aliases::ViewAliases,
    BTreeMap<FindingKey, VecDeque<String>>,
);
pub fn sites(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    config: &NoMistakesConfig,
    advisories: &[RuleFinding],
    suppressed: &[SuppressedFinding],
    sql: &mut SqlFingerprints,
) -> Vec<BaselineSite> {
    sites_with_failures(root, sources, facts, config, advisories, suppressed, sql).0
}
pub fn sites_with_failures(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    config: &NoMistakesConfig,
    advisories: &[RuleFinding],
    suppressed: &[SuppressedFinding],
    sql: &mut SqlFingerprints,
) -> (Vec<BaselineSite>, Vec<CheckFailure>) {
    let mut files = BTreeMap::new();
    let projects = ProjectPaths::new(root, config);
    let mut sites: Vec<_> = advisories
        .iter()
        .filter(|finding| !coverage::applies(finding))
        .map(|finding| {
            let file = relative_slash_path(root, Path::new(&finding.file));
            let location = (finding.file.as_str(), finding.line, finding.rule.as_str());
            if let Some(identity) = duplicate_identity(
                facts,
                &finding.rule,
                location.0,
                location.1,
                &finding.message,
            ) {
                return duplicate_site(identity, file, finding.line, &finding.message, None);
            }
            let external = external_file(&projects, &finding.rule, &finding.file);
            let source_root = external.as_ref().map_or(root, |path| path.root());
            let relative = external.as_ref().map(|path| path.relative());
            let source_file = relative.as_deref().unwrap_or(location.0);
            let (source, span) = line_at(
                &mut files,
                sources,
                source_root,
                (source_file, location.1, directive_line_rule(finding)),
            );
            let mut site = site_with_sql(
                root,
                facts,
                sql,
                &finding.file,
                SiteInput {
                    rule: &finding.rule,
                    file,
                    line: Some(finding.line),
                    source,
                    message: &finding.message,
                    legacy_message: None,
                    target: finding.target.as_deref(),
                    import: finding.import.as_deref(),
                    exemption: None,
                    sql: None,
                },
                span,
            );
            if let Some(external) = external {
                site.diagnostic_file = Some(std::mem::replace(&mut site.file, external.key()));
            }
            site.analysis_profiles = merged::allow_profiles(config, finding);
            site
        })
        .collect();
    let (coverage_sites, failures) = coverage::sites(root, sources, facts, advisories);
    sites.extend(coverage_sites);
    for finding in suppressed.iter().filter(|finding| {
        finding.native_advisory
            || finding.domain == "advisories"
            || config.rule_is_advisory(&finding.rule)
    }) {
        let line = finding.line.map(|line| line.max(1));
        let file = relative_slash_path(root, Path::new(&finding.file));
        let duplicate = line.and_then(|line| {
            duplicate_identity(facts, &finding.rule, &finding.file, line, &finding.reason)
        });
        let source_root = duplicate
            .as_ref()
            .and_then(|identity| identity.project.as_ref())
            .map_or(root, |project| project.root.as_path());
        let source_path = projects
            .external_displayed(&finding.source_file)
            .map_or_else(
                || resolve(root, Path::new(&finding.source_file)),
                |path| path.native_path(),
            );
        let track_quotes =
            !no_mistakes_rule_kernel::suppression::markdown_prose(&finding.source_file);
        let reason = sources
            .guarded_regular_path(source_root, &source_path)
            .and_then(|path| sources.suppressions_for_path(&path))
            .and_then(|index| {
                index.directive_reason(&finding.rule, &finding.directive, track_quotes)
            });
        if let (Some(identity), Some(line)) = (duplicate, line) {
            sites.push(duplicate_site(
                identity,
                file,
                line,
                &finding.reason,
                reason,
            ));
            continue;
        }
        let external = external_file(&projects, &finding.rule, &finding.file);
        let source_root = external.as_ref().map_or(root, |path| path.root());
        let (source, span, meta) = if let Some(line) = line {
            let location = (finding.file.as_str(), line, finding.rule.as_str());
            let (mut source, span) = line_at(&mut files, sources, source_root, location);
            if finding.directive.kind == SuppressionDirectiveKind::Line
                && finding.directive.line == line
                && finding.source_file == finding.file
            {
                source = without_line_directive(source);
            }
            let meta = sql.take_metadata(&finding.rule, &finding.file, line, &finding.reason);
            (source, span, meta)
        } else {
            ("", None, (None, None))
        };
        let mut site = site_with_sql(
            root,
            facts,
            sql,
            &finding.file,
            SiteInput {
                rule: &finding.rule,
                file,
                line,
                source,
                message: &finding.reason,
                legacy_message: None,
                target: meta.0.as_deref(),
                import: meta.1.as_deref(),
                exemption: reason,
                sql: None,
            },
            span,
        );
        if let Some(external) = external {
            site.diagnostic_file = Some(std::mem::replace(&mut site.file, external.key()));
        }
        sites.push(site);
    }
    sql.3.attach(&mut sites);
    let expanded =
        native::expand_findings(facts, sql.expand_owners(merged::expand(root, facts, sites)));
    (expanded, failures)
}

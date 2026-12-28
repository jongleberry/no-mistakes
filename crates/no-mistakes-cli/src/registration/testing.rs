//! Thin testing rule adapters registered with the core rule set.

mod ci_path_coverage;
mod correspondence;
mod coverage_patch;
mod duplicate_bodies;
mod dynamic_imports;
mod live_scan_rust;
mod policy;
mod reliability;
mod skips;

use no_mistakes_core::codebase::rules::allow_audit::ExceptionAudit;
use no_mistakes_core::codebase::rules::rule_set::{
    TestEmailDomainPolicyRule, TestFixtureSizeCapRule, TestNoDependencyPinsRule, TestingRules,
    VitestProjectMappingRule, VitestTestCorrespondenceRule,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rules_testing::test_email_domain_policy::{
    self as email_domain, check_file_with_sources, AuditSink,
};
use no_mistakes_rules_testing::test_fixture_size_cap as fixture_size;
use no_mistakes_rules_testing::test_no_dependency_pins as dep_pins;
use no_mistakes_rules_testing::vitest_project_mapping::{self as project_mapping, VitestProject};
use no_mistakes_rules_testing::vitest_test_correspondence as test_correspondence;
use rayon::prelude::*;
use std::path::Path;

struct ExceptionAuditSink<'a>(&'a ExceptionAudit);

impl AuditSink for ExceptionAuditSink<'_> {
    fn checked(&self, path: &Path) {
        self.0.checked(path);
    }

    fn suppress(&self, matches: &mut dyn Iterator<Item = bool>) -> bool {
        self.0.audit.usage.suppress(matches)
    }
}

pub(crate) static RULES: TestingRules = TestingRules {
    coverage_patch: coverage_patch::RULE,
    test_correspondence: correspondence::RULE,
    test_email_domain_policy: TestEmailDomainPolicyRule {
        check_application: |root, config, rule, files, sources| {
            let opts: email_domain::Options = rule.try_rule_options()?;
            opts.validate()?;
            if opts.banned_domains.as_ref().is_none_or(Vec::is_empty) {
                return Ok(Vec::new());
            }
            let compiled = email_domain::compile_options(&opts)?;
            let audit = ExceptionAudit::new(
                root,
                config,
                rule,
                sources,
                "allowedEmailPatterns",
                &opts.allowed_email_patterns,
            );
            let sink = ExceptionAuditSink(&audit);
            let mut findings: Vec<_> = files
                .par_iter()
                .flat_map(|path| {
                    check_file_with_sources(root, path, &compiled, sources, Some(&sink))
                })
                .collect();
            findings.extend(audit.finish(sources, |path| {
                let rel = relative_slash_path(root, path);
                compiled.extensions.iter().any(|ext| rel.ends_with(ext))
            }));
            Ok(findings)
        },
    },
    test_fixture_size_cap: TestFixtureSizeCapRule {
        validate: |rule| fixture_size::compile_options(&rule.strict_rule_options()?).map(drop),
        check_application: |root, config, rule, files, sources, session| {
            let opts: fixture_size::Options = rule.try_rule_options()?;
            let compiled = fixture_size::compile_options(&opts)?;
            if compiled.threshold.is_none() {
                return Ok((Vec::new(), Vec::new()));
            }
            let selectors: Vec<_> = opts.exemptions.iter().map(u64::to_string).collect();
            let audit = ExceptionAudit::new(root, config, rule, sources, "exemptions", &selectors);
            let findings: Vec<_> = files
                .par_iter()
                .filter_map(|path| {
                    let findings = fixture_size::scan_file_audited(
                        root,
                        path,
                        &compiled,
                        sources,
                        Some(&audit.audit.usage),
                    )?;
                    audit.checked(path);
                    Some(findings)
                })
                .flatten()
                .collect();
            let stale = audit.finish_application(root, config, rule, sources, session, |path| {
                compiled.includes(root, path)
            })?;
            Ok((findings, stale))
        },
    },
    test_no_dependency_pins: TestNoDependencyPinsRule {
        validate: |rule| dep_pins::compile_options(&rule.strict_rule_options()?).map(drop),
        scan_with_sources: |root, rule, files, sources| {
            let opts: dep_pins::Options = rule.try_rule_options()?;
            dep_pins::scan_with_sources(root, &opts, files, sources)
        },
    },
    test_no_duplicate_bodies: duplicate_bodies::RULE,
    test_no_live_repository_scan: live_scan_rust::RULE,
    test_no_skips: skips::RULE,
    test_no_unmocked_dynamic_imports: dynamic_imports::RULE,
    test_reliability: reliability::RULE,
    vitest_ci_path_coverage: ci_path_coverage::RULE,
    vitest_project_mapping: VitestProjectMappingRule {
        scan_projects: |root, opts, files, target_roots, projects| {
            let mapped: Vec<VitestProject> = projects
                .iter()
                .cloned()
                .map(|project| VitestProject {
                    include: project.include,
                    name: project.name,
                    explicit: project.explicit,
                    scope: project.scope,
                    unproven_include: project.unproven_include,
                    any_folder: project.any_folder,
                    exclude: project.exclude,
                })
                .collect();
            project_mapping::scan_projects(root, opts, files, target_roots, &mapped)
        },
    },
    vitest_project_policy: policy::RULE,
    vitest_test_correspondence: VitestTestCorrespondenceRule {
        validate: |rule| {
            rule.strict_rule_options::<test_correspondence::Options>()
                .map(drop)
        },
        scope_and_scan: |root, rule, config_file, files| {
            let opts: test_correspondence::Options = rule.try_rule_options()?;
            let mut findings = test_correspondence::scope_findings(&opts, config_file);
            findings.extend(test_correspondence::scan(root, &opts, files)?);
            Ok(findings)
        },
    },
};

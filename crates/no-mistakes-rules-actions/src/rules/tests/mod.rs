// no-mistakes-disable-file test-correspondence: shared test harness for rules:: unit tests

mod config;
mod directives;
pub(crate) use config::*;

use crate::rules::host::{ActionsRuleHost, PositionalYaml, YamlParseError};
use crate::yaml_document::{Document, SingleDocumentError};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::{
    rule_option, EffectiveRuleAnalysis, Effort, Unanalyzable,
};
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::{
    ProjectScope, RulePathFilter, RuleScope as KernelScope,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::suppression::SuppressionSources;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type SourceCache = Mutex<HashMap<PathBuf, Result<Arc<str>, Arc<std::io::Error>>>>;

pub(crate) struct TestActionsHost<'a> {
    pub(crate) root: &'a Path,
    pub(crate) config: TestConfig,
    pub(crate) complete_inventory: bool,
    pub(crate) git_index: Vec<PathBuf>,
    pub(crate) physical_reads: AtomicUsize,
    strict_cache: SourceCache,
    lossy_cache: SourceCache,
    guarded_workflows: Mutex<HashSet<PathBuf>>,
}

impl<'a> TestActionsHost<'a> {
    pub(crate) fn new(root: &'a Path, config: &TestConfig) -> Self {
        Self {
            root,
            config: config.clone(),
            complete_inventory: true,
            git_index: Vec::new(),
            physical_reads: AtomicUsize::new(0),
            strict_cache: Mutex::new(HashMap::new()),
            lossy_cache: Mutex::new(HashMap::new()),
            guarded_workflows: Mutex::new(HashSet::new()),
        }
    }

    pub(crate) fn physical_read_count(&self) -> usize {
        self.physical_reads.load(Ordering::Relaxed)
    }

    pub(crate) fn mark_unreadable(&self, path: &Path) {
        let err = Arc::new(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "simulated unreadable workflow",
        ));
        self.strict_cache
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), Err(Arc::clone(&err)));
        self.lossy_cache
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), Err(err));
    }
}

impl RuleSources for TestActionsHost<'_> {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        if let Some(cached) = self.strict_cache.lock().unwrap().get(path) {
            return cached.clone();
        }
        self.physical_reads.fetch_add(1, Ordering::Relaxed);
        let result = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Arc::<str>::from)
                .map_err(|e| Arc::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e))),
            Err(err) => Err(Arc::new(err)),
        };
        self.strict_cache
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), result.clone());
        result
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        if let Some(cached) = self.lossy_cache.lock().unwrap().get(path) {
            return cached.clone();
        }
        self.physical_reads.fetch_add(1, Ordering::Relaxed);
        let result = match std::fs::read(path) {
            Ok(bytes) => Ok(Arc::<str>::from(
                String::from_utf8_lossy(&bytes).into_owned(),
            )),
            Err(err) => Err(Arc::new(err)),
        };
        self.lossy_cache
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), result.clone());
        result
    }
}

impl SuppressionSources for TestActionsHost<'_> {
    type Index = directives::SimpleDirectiveIndex;
    const ALLOW_ABSOLUTE_PATHS: bool = false;

    fn load_index(
        &self,
        _root: &Path,
        candidate: &Path,
        _is_absolute: bool,
    ) -> Option<Self::Index> {
        let source = std::fs::read_to_string(candidate).ok()?;
        Some(directives::SimpleDirectiveIndex::new(source))
    }
}

impl ActionsRuleHost for TestActionsHost<'_> {
    fn root(&self) -> &Path {
        self.root
    }

    fn resolve_path(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        }
    }

    fn rule_applications(&self, rule_id: &str) -> Vec<&RuleDef> {
        self.config
            .rules
            .iter()
            .filter(|rule| {
                rule.enabled
                    && rule.rule == rule_id
                    && (rule.applies_to_repository()
                        || rule
                            .projects
                            .iter()
                            .any(|name| self.config.projects.contains_key(name)))
            })
            .collect()
    }

    fn effective_rule_analysis(&self, rule: &RuleDef) -> Result<EffectiveRuleAnalysis> {
        if let Some(resolved) = rule.resolved_analysis {
            let mut policy = resolved;
            if policy.unanalyzable == Unanalyzable::Error {
                policy.unanalyzable = Unanalyzable::Report;
            }
            return Ok(policy);
        }
        let effort = rule
            .configured_effort()?
            .or(self.config.effort)
            .unwrap_or(Effort::Max);
        let default_ua = if matches!(
            rule.rule.as_str(),
            "github-actions-env-policy" | "github-actions-no-insta-snapshot-updates"
        ) {
            Unanalyzable::Advise
        } else {
            Unanalyzable::Report
        };
        let mut unanalyzable = rule_option::<Unanalyzable>(rule, "unanalyzable")?
            .or(self.config.unanalyzable)
            .unwrap_or(default_ua);
        if unanalyzable == Unanalyzable::Error {
            unanalyzable = Unanalyzable::Report;
        }
        Ok(EffectiveRuleAnalysis {
            effort,
            unanalyzable,
        })
    }

    fn unanalyzable_override(&self) -> Option<Unanalyzable> {
        self.config.unanalyzable
    }

    fn rule_path_filter(&self, rule: &RuleDef) -> Result<RulePathFilter> {
        let projects: Vec<(String, PathBuf, &[String], &[String])> = rule
            .projects
            .iter()
            .filter_map(|name| {
                let project = self.config.projects.get(name)?;
                let root = project.root.as_deref().map_or_else(
                    || self.root.to_path_buf(),
                    |p| self.resolve_path(Path::new(p)),
                );
                Some((
                    name.clone(),
                    root,
                    project.include.as_slice(),
                    project.exclude.as_slice(),
                ))
            })
            .collect();
        RulePathFilter::new(
            self.root,
            KernelScope {
                id: &rule.rule,
                include: &rule.include,
                exclude: &rule.exclude,
                repository: rule.applies_to_repository(),
                allow_external_projects: rule.scope == Some(RuleScope::Repository),
            },
            projects.iter().map(|(name, root, inc, exc)| ProjectScope {
                name,
                root: root.clone(),
                include: inc,
                exclude: exc,
            }),
        )
    }

    fn filter_rule_files(&self, rule: &RuleDef, files: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let filter = self.rule_path_filter(rule)?;
        Ok(files
            .iter()
            .filter(|p| filter.is_match(p))
            .cloned()
            .collect())
    }

    fn selected_rule_files(&self, rule: &RuleDef, all_files: &[PathBuf]) -> Result<Vec<PathBuf>> {
        self.selected_rule_files_with_roots(rule, all_files)
            .map(|(files, _)| files)
    }

    fn selected_rule_files_with_roots(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        let roots = self.target_roots(rule);
        let filtered = all_files
            .iter()
            .filter(|path| self.allowed_by_roots_and_skip(path, &roots))
            .cloned()
            .collect::<Vec<_>>();
        Ok((self.filter_rule_files(rule, &filtered)?, roots))
    }

    fn selected_rule_files_with_roots_and_sources(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        self.selected_rule_files_with_roots(rule, all_files)
    }

    fn selected_rule_files_matching_with_sources(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
        matches: &(dyn Fn(&Path) -> bool + Sync),
    ) -> Result<Vec<PathBuf>> {
        let (files, _) = self.selected_rule_files_with_roots(rule, all_files)?;
        Ok(files.into_iter().filter(|path| matches(path)).collect())
    }

    fn target_roots(&self, rule: &RuleDef) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if rule.applies_to_repository() {
            roots.push(self.root.to_path_buf());
        }
        for name in &rule.projects {
            if let Some(project) = self.config.projects.get(name) {
                let root = project.root.as_deref().map_or_else(
                    || self.root.to_path_buf(),
                    |p| self.resolve_path(Path::new(p)),
                );
                roots.push(root);
            }
        }
        roots.sort();
        roots.dedup();
        roots
    }

    fn allowed_by_roots_and_skip(&self, path: &Path, roots: &[PathBuf]) -> bool {
        if !roots.iter().any(|r| path.starts_with(r)) {
            return false;
        }
        let rel = relative_slash_path(self.root, path);
        !self
            .config
            .filesystem
            .skip_directories
            .iter()
            .any(|skip| rel.split('/').any(|seg| seg == skip.as_str()))
    }

    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        let source = self.read_path(path).map_err(|e| YamlParseError {
            line: 1,
            message: e.to_string(),
        })?;
        self.parse_loaded_yaml(path, &source, false)
    }

    fn parse_yaml_documents_path(&self, path: &Path) -> Result<(), String> {
        let source = self.read_path(path).map_err(|e| e.to_string())?;
        for doc in serde_yaml::Deserializer::from_str(&source) {
            <serde_yaml::Value as serde::Deserialize>::deserialize(doc)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn positional_yaml(&self, _path: &Path, source: &str) -> Arc<PositionalYaml> {
        let (document, incomplete_line) = Document::parse_with_comments(source);
        let recovery = incomplete_line.and_then(|_| Document::parse_with_scalars(source));
        Arc::new(PositionalYaml {
            document,
            incomplete_line,
            recovery,
        })
    }

    fn parse_loaded_yaml(
        &self,
        _path: &Path,
        source: &str,
        trim_bom: bool,
    ) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        let text = if trim_bom {
            source.trim_start_matches('\u{feff}')
        } else {
            source
        };
        serde_yaml::from_str(text)
            .map(Arc::new)
            .map_err(|err| YamlParseError {
                line: err.location().map_or(1, |loc| loc.line()),
                message: err.to_string(),
            })
    }

    fn parse_loaded_positional_yaml(
        &self,
        _path: &Path,
        source: &str,
    ) -> Result<Arc<Document>, SingleDocumentError> {
        Document::parse_single_with_scalars(source.trim_start_matches('\u{feff}')).map(Arc::new)
    }

    fn is_workflow_path(&self, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(self.resolve_path(Path::new(".github/workflows"))) else {
            return false;
        };
        rel.components().count() == 1
    }

    fn workflow_in_root(&self, path: &Path) -> Result<bool, Arc<std::io::Error>> {
        let canonical_root = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.to_path_buf());
        match path.canonicalize() {
            Ok(p) => Ok(p.starts_with(canonical_root)),
            Err(e) => Err(Arc::new(e)),
        }
    }

    fn guard_workflows(&self, paths: Vec<PathBuf>) {
        self.guarded_workflows.lock().unwrap().extend(paths);
    }

    fn workflow_is_guarded(&self, path: &Path) -> bool {
        self.guarded_workflows.lock().unwrap().contains(path)
    }

    fn missing_allow_audit_scope_incomplete(&self) -> bool {
        !self.complete_inventory
    }

    fn missing_file_findings(
        &self,
        _rule: &RuleDef,
        _option: &str,
        _entries: &[(String, String)],
    ) -> Vec<RuleFinding> {
        // TestConfig defaults unused-allow auditing to Ignore unless opted in, matching NoMistakesConfig.
        Vec::new()
    }

    fn suppress_for_path(&self, path: &Path, findings: &mut Vec<RuleFinding>) {
        if findings.is_empty() {
            return;
        }
        if let Some(index) = self.load_index(self.root, path, false) {
            no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index(findings, &index);
        }
    }

    fn suppress_with_source(&self, findings: &mut Vec<RuleFinding>, source: &str) {
        directives::suppress_with_source(findings, source);
    }

    fn has_disable_file_comment(&self, source: &str, rule_id: &str) -> bool {
        directives::has_disable_file_comment(source, rule_id)
    }

    fn file_disabled(&self, path: &Path, rule_id: &str) -> bool {
        no_mistakes_rule_kernel::suppression::SuppressionSources::load_index(
            self, self.root, path, false,
        )
        .is_some_and(|index| {
            no_mistakes_rule_kernel::suppression::SuppressionIndex::matching(
                &index, rule_id, None, true,
            )
            .is_some()
        })
    }

    fn skip_empty_allow_audit(&self, _rule: &RuleDef, allow_empty: bool) -> bool {
        !self.complete_inventory || allow_empty
    }

    fn validated_regular_path(&self, candidate: &Path) -> Option<PathBuf> {
        let canonical_root = self.root.canonicalize().ok()?;
        let canonical = candidate.canonicalize().ok()?;
        (canonical.starts_with(canonical_root) && canonical.is_file())
            .then_some(candidate.to_path_buf())
    }

    fn git_index_paths_for(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>> {
        if self.git_index.is_empty() {
            return Vec::new();
        }
        let sorted = Arc::new({
            let mut paths = self.git_index.clone();
            paths.sort();
            paths
        });
        roots.iter().map(|_| Arc::clone(&sorted)).collect()
    }

    fn collect_config_errors(
        &self,
        _config_path: Option<&Path>,
        rule_id: &str,
        collect: &(dyn Fn(&RuleDef) -> Result<BTreeSet<String>> + Sync),
        errors: &mut Vec<String>,
    ) {
        for rule in self.rule_applications(rule_id) {
            let app_errors = collect(rule).unwrap_or_else(|e| {
                let mut set = BTreeSet::from([format!("{e:#}")]);
                if let Err(filter_err) = self.rule_path_filter(rule) {
                    set.insert(format!("{filter_err:#}"));
                }
                set
            });
            errors.extend(app_errors);
        }
    }

    fn is_valid_branch_name(&self, ref_name: &str) -> bool {
        let Some(branch) = ref_name.strip_prefix("refs/heads/") else {
            return false;
        };
        !branch.is_empty()
            && !branch.starts_with('/')
            && !branch.ends_with('/')
            && !branch.ends_with('.')
            && !branch.contains("..")
            && !branch.contains("//")
            && !branch.contains("@{")
            && !branch.chars().any(|c| {
                c.is_control() || matches!(c, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\')
            })
    }
}

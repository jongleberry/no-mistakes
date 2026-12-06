use anyhow::Result;
use no_mistakes_rule_kernel::config::queues::{
    QueueConfig, QueueFactoryRoles, QueuesTopLevelConfig,
};
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_sources, DisableDirective, SuppressionIndex, SuppressionSources,
    SuppressionTarget,
};
use no_mistakes_rules_queues::extract::{
    extract_program_with_scoping, needs_enqueue_scoping, needs_job_id_scoping,
    needs_rate_limit_scoping, needs_scheduler_scoping, needs_wait_scoping, waits_in_scope,
    FileFacts,
};
use no_mistakes_rules_queues::graph_build::build_report;
use no_mistakes_rules_queues::graph_model::{build_filter, ProjectReport};
use no_mistakes_rules_queues::{
    resolve_queue_relationships_with_resolver, CheckFinding, EmptyTestScope, PathRemapper,
};
use no_mistakes_ts_analysis::fx::PathSet;
use no_mistakes_ts_analysis::text::is_skipped_dir;
use no_mistakes_ts_analysis::ts_resolver::{
    normalize_path, resolve_tsconfig_from_visible, ImportResolver, TsConfig,
};
use oxc_ast::ast::Program;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const TS_JS_EXTENSIONS: &[&str] = &["js", "jsx", "mjs", "mts", "cjs", "cts", "ts", "tsx"];

#[derive(Deserialize, Default)]
#[serde(default)]
struct TestConfig {
    queues: QueuesTopLevelConfig,
    projects: BTreeMap<String, TestProject>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TestProject {
    root: Option<String>,
    queues: QueueConfig,
}

impl TestConfig {
    fn roles(&self) -> QueueFactoryRoles {
        self.queues.factories.clone().with_project_wait_scopes_from(
            self.projects
                .values()
                .map(|p| (p.root.as_deref(), p.queues.wait_scopes.as_slice())),
        )
    }
}

struct FactsPathRemapper {
    paths: PathSet,
}

impl FactsPathRemapper {
    fn from_facts(facts: &HashMap<PathBuf, FileFacts>) -> Self {
        Self {
            paths: facts.keys().cloned().collect(),
        }
    }
}

impl PathRemapper for FactsPathRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        let normalized = normalize_path(path);
        if self.paths.contains(&normalized) {
            return Some(normalized);
        }
        let canonical = path.canonicalize().ok()?;
        let canonical = normalize_path(&canonical);
        self.paths.contains(&canonical).then_some(canonical)
    }
}

struct TestDirectiveIndex {
    source: String,
}

impl SuppressionIndex for TestDirectiveIndex {
    fn matching(&self, rule: &str, line: Option<u32>, _: bool) -> Option<DisableDirective> {
        for (idx, text) in self.source.lines().enumerate() {
            let dir_line = (idx + 1) as u32;
            let Some((_, rest)) = text.split_once("//") else {
                continue;
            };
            let rest = rest.trim_start();
            let (kind, tail) = if let Some(after) = rest.strip_prefix("no-mistakes-disable-file") {
                ("file", after)
            } else if let Some(after) = rest.strip_prefix("no-mistakes-disable-next-line") {
                ("next-line", after)
            } else if let Some(after) = rest.strip_prefix("no-mistakes-disable-line") {
                ("line", after)
            } else {
                continue;
            };
            let rules_part = tail.split(':').next().unwrap_or("");
            if !rules_part
                .split(|c: char| c.is_whitespace() || c == ',')
                .any(|item| item == rule)
            {
                continue;
            }
            match kind {
                "file" => return Some(DisableDirective::File { line: dir_line }),
                "next-line" if Some(dir_line + 1) == line => {
                    return Some(DisableDirective::NextLine { line: dir_line });
                }
                "line" if Some(dir_line) == line => {
                    return Some(DisableDirective::Line { line: dir_line });
                }
                _ => {}
            }
        }
        None
    }
}

struct DiskSources;

impl SuppressionSources for DiskSources {
    type Index = TestDirectiveIndex;
    const ALLOW_ABSOLUTE_PATHS: bool = true;

    fn load_index(&self, root: &Path, candidate: &Path, is_absolute: bool) -> Option<Self::Index> {
        let path = if is_absolute {
            candidate.to_path_buf()
        } else {
            root.join(candidate)
        };
        let source = std::fs::read_to_string(path).ok()?;
        Some(TestDirectiveIndex { source })
    }
}

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
}

pub fn discover_visible_paths(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_visible(root, &mut out);
    out.sort();
    out
}

pub fn discover_source_files(root: &Path) -> Vec<PathBuf> {
    discover_visible_paths(root)
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
        })
        .collect()
}

fn walk_visible(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if path.is_dir() {
            if !name_str.starts_with('.') && !is_skipped_dir(&name_str) {
                walk_visible(&path, out);
            }
            continue;
        }
        out.push(path);
    }
}

pub fn load_tsconfig(root: &Path, explicit: Option<&Path>) -> Result<TsConfig> {
    let visible = discover_visible_paths(root);
    resolve_tsconfig_from_visible(explicit, root, &visible)
}

pub fn extract_program_with_factories(
    path: &Path,
    source: &str,
    program: &Program<'_>,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
    root: &Path,
) -> FileFacts {
    let record_waits = waits_in_scope(path, root, &roles.wait_scopes);
    let semantic = (needs_job_id_scoping(source)
        || needs_enqueue_scoping(source, roles)
        || needs_rate_limit_scoping(source)
        || needs_scheduler_scoping(source, roles)
        || (record_waits && needs_wait_scoping(source, roles)))
    .then(|| oxc_semantic::SemanticBuilder::new().build(program));
    extract_program_with_scoping(
        path,
        source,
        program,
        factory_names,
        roles,
        record_waits,
        semantic.as_ref().map(|built| built.semantic.scoping()),
    )
}

pub fn extract_file_with_factories(path: &Path, factory_names: &[String]) -> Result<FileFacts> {
    let source = std::fs::read_to_string(path)?;
    no_mistakes_ts_facts::ast::with_program(path, &source, |program, _| {
        extract_program_with_factories(
            path,
            &source,
            program,
            factory_names,
            &QueueFactoryRoles::default(),
            path,
        )
    })
}

pub struct PreparedTestProject {
    pub root: PathBuf,
    pub facts: HashMap<PathBuf, FileFacts>,
    tsconfig: TsConfig,
    visible_set: PathSet,
}

impl PreparedTestProject {
    pub fn resolver(&self) -> ImportResolver<'_> {
        ImportResolver::new(&self.tsconfig)
            .with_queue_compatibility(&self.root)
            .with_visible(&self.visible_set)
    }
}

pub fn prepare_test_project(
    root: &Path,
    tsconfig_path: Option<&Path>,
    filters: &[String],
) -> Result<PreparedTestProject> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let config_path = root.join(".no-mistakes.yml");
    let config: TestConfig = if config_path.is_file() {
        serde_yaml::from_str(&std::fs::read_to_string(&config_path)?)?
    } else {
        TestConfig::default()
    };
    let visible_paths = discover_visible_paths(&root);
    let visible: Vec<PathBuf> = visible_paths
        .iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
        })
        .cloned()
        .collect();
    let visible_set: PathSet = visible.iter().map(|path| normalize_path(path)).collect();
    let tsconfig = resolve_tsconfig_from_visible(tsconfig_path, &root, &visible_paths)?;
    let filter = build_filter(filters)?;
    let roles = config.roles();
    let factory_names = roles.queue_names();
    let mut facts = HashMap::new();
    for path in &visible {
        if filter
            .as_ref()
            .is_some_and(|f| !f.is_match(path.strip_prefix(&root).unwrap_or(path)))
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let file_facts = no_mistakes_ts_facts::ast::with_program(path, &source, |program, _| {
            extract_program_with_factories(path, &source, program, &factory_names, &roles, &root)
        })?;
        facts.insert(normalize_path(path), file_facts);
    }
    no_mistakes_rules_queues::job_options::stamp(&mut facts, &config.queues);
    Ok(PreparedTestProject {
        root,
        facts,
        tsconfig,
        visible_set,
    })
}

pub fn analyze_project(
    root: &Path,
    tsconfig_path: Option<&Path>,
    filters: &[String],
) -> Result<ProjectReport> {
    let prepared = prepare_test_project(root, tsconfig_path, filters)?;
    let resolver = prepared.resolver();
    let remapper = FactsPathRemapper::from_facts(&prepared.facts);
    Ok(resolve_queue_relationships_with_resolver(
        &prepared.root,
        &prepared.facts,
        &resolver,
        &remapper,
        &EmptyTestScope,
        |root, producers, workers, facts| {
            build_report(root, producers, workers, facts, &EmptyTestScope)
        },
    ))
}

pub fn suppress_queue_findings(root: &Path, findings: &mut Vec<CheckFinding>) {
    suppress_domain_findings_with_sources(root, findings, &DiskSources, |finding| {
        SuppressionTarget {
            domain: "queues",
            rule: "queues-check",
            file: &finding.file,
            line: Some(finding.line),
            reason: &finding.message,
            identity: None,
        }
    });
}

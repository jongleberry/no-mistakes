use super::super::shared::{resolve_target, Target};
use super::kind::Frontend;
use super::native;
use super::view::{LangFactProjection, View};

pub(super) use super::kind::frontend;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::lang_frontends::{lang_config_from_v2, CollectedLangFacts};
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub struct PreparedLangContext<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub visible_paths: &'a VisiblePathSnapshot,
    pub sources: &'a Arc<SourceStore>,
    pub session: &'a Arc<AnalysisSession>,
}

pub(super) struct Corpus {
    pub root: PathBuf,
    pub files: Arc<Vec<PathBuf>>,
    pub sources: Arc<SourceStore>,
    pub config: NoMistakesConfig,
    pub session: Arc<AnalysisSession>,
    collected: OnceLock<Arc<CollectedLangFacts>>,
}

impl Corpus {
    pub(super) fn from_prepared(prepared: PreparedLangContext<'_>) -> Self {
        let mut files = crate::codebase::ts_source::discover_files_from_visible(
            prepared.root,
            &[],
            prepared.visible_paths.paths_for(prepared.root).as_ref(),
        );
        crate::codebase::ts_source::sort_os_str_paths(&mut files);
        files.dedup();
        Self {
            root: prepared.root.to_path_buf(),
            files: Arc::new(files),
            sources: Arc::clone(prepared.sources),
            config: prepared.config.clone(),
            session: Arc::clone(prepared.session),
            collected: OnceLock::new(),
        }
    }

    pub(super) fn collected(&self) -> &Arc<CollectedLangFacts> {
        self.collected.get_or_init(|| {
            self.session.lang_frontend_facts(
                &self.root,
                &self.files,
                &lang_config_from_v2(&self.config),
                &self.sources,
            )
        })
    }
}

pub(super) fn prepare_file(
    file: &Path,
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<View>> {
    let Some(kind) = frontend(file) else {
        return Ok(None);
    };
    let target = resolve_target(file, root, None)?;
    let corpus = open_corpus(&target, config)?;
    dead_export_view(&corpus, &target.abs_file, kind).map(Some)
}

pub(super) fn prepare_file_with_prepared(
    file: &Path,
    prepared: PreparedLangContext<'_>,
) -> Result<Option<View>> {
    let Some(kind) = frontend(file) else {
        return Ok(None);
    };
    let corpus = Corpus::from_prepared(prepared);
    let abs_file = super::super::shared::resolve_input_file_checked(file, corpus.root.as_path())?;
    dead_export_view(&corpus, &abs_file, kind).map(Some)
}

// Reduced C# calls need invocation facts in both standalone and batched queries.
fn dead_export_view(corpus: &Corpus, file: &Path, kind: Frontend) -> Result<View> {
    if kind == Frontend::Dotnet && native::configured(&corpus.config, kind) {
        return native::dotnet_view(
            corpus,
            file,
            crate::codebase::dotnet::InvocationDemand::ExtensionsOf(file),
        );
    }
    prepare_file_in_corpus(corpus, file, kind)
}

pub(super) fn prepare_file_in_corpus(
    corpus: &Corpus,
    abs_file: &Path,
    kind: Frontend,
) -> Result<View> {
    if !native::configured(&corpus.config, kind) {
        bail!(
            "{} is not in a configured {} package list",
            rel(abs_file, &corpus.root),
            kind.label()
        );
    }
    match kind {
        Frontend::Swift => native::swift_view(corpus, abs_file),
        Frontend::Dotnet => native::dotnet_view(corpus, abs_file, false),
        other => lang_view(corpus, abs_file, other),
    }
}

pub(super) fn open_corpus(target: &Target, config: Option<&Path>) -> Result<Corpus> {
    let config = target.config(config).context("loading .no-mistakes.yml")?;
    Ok(Corpus::from_prepared(PreparedLangContext {
        root: &target.root,
        config: config.as_ref(),
        visible_paths: target.visible_paths.as_ref(),
        sources: &target.sources,
        session: &target.session,
    }))
}

fn lang_view(corpus: &Corpus, abs_file: &Path, kind: Frontend) -> Result<View> {
    let (project, import_kind, ref_kind): (LangFactProjection, _, _) = match kind {
        Frontend::Python => (
            |facts| &facts.python,
            EdgeKind::PythonImport,
            EdgeKind::PythonReference,
        ),
        Frontend::Go => (|facts| &facts.go, EdgeKind::GoImport, EdgeKind::GoReference),
        Frontend::Rust => (|facts| &facts.rust, EdgeKind::RustUse, EdgeKind::RustUse),
        Frontend::Ruby => (
            |facts| &facts.ruby,
            EdgeKind::RubyRequire,
            EdgeKind::RubyReference,
        ),
        Frontend::Php => (|facts| &facts.php, EdgeKind::PhpUse, EdgeKind::PhpUse),
        Frontend::Java => (
            |facts| &facts.java,
            EdgeKind::JavaImport,
            EdgeKind::JavaReference,
        ),
        Frontend::Kotlin => (
            |facts| &facts.kotlin,
            EdgeKind::KotlinImport,
            EdgeKind::KotlinReference,
        ),
        Frontend::Elixir => (
            |facts| &facts.elixir,
            EdgeKind::ElixirImport,
            EdgeKind::ElixirReference,
        ),
        Frontend::Dart => (
            |facts| &facts.dart,
            EdgeKind::DartImport,
            EdgeKind::DartReference,
        ),
        Frontend::Swift | Frontend::Dotnet => {
            bail!("native language files use their own fact maps")
        }
    };
    let collected = corpus.collected();
    let Some(file) = project(collected).files.get(abs_file) else {
        bail!(
            "{} is outside the configured {} packages",
            rel(abs_file, &corpus.root),
            kind.label()
        );
    };
    Ok(View::lang(
        corpus,
        abs_file,
        kind,
        file.declarations.clone(),
        file.imports.clone(),
        Arc::clone(collected),
        project,
        (import_kind, ref_kind),
    ))
}

pub(super) fn rel(path: &Path, root: &Path) -> String {
    crate::codebase::queries::shared::rel_str(path, root)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod native_bail;

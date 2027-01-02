use crate::codebase::dependencies::graph::Edge;
use no_mistakes_playwright::analysis::browser_setting_warnings::BrowserSettingUse;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// What the Playwright specs of a graph open.
#[derive(Default)]
#[doc(hidden)]
pub struct PlaywrightRouteEdges {
    #[doc(hidden)]
    pub edges: Vec<Edge>,
    pub(crate) navigations: PlaywrightNavigations,
}

#[derive(Default)]
pub struct PlaywrightNavigations {
    pub(crate) limited: std::collections::BTreeSet<PathBuf>,
    pub(crate) config_warnings: std::collections::BTreeMap<PathBuf, String>,
    pub(crate) uncertain_suites: std::collections::BTreeSet<(PathBuf, u32, String)>,
    pub(crate) unread: Vec<UnreadNavigation>,
    /// Each spec with a URL it opens, also one that no page answers any more.
    pub(crate) opened: Vec<(PathBuf, String)>,
    /// The URLs that match nothing because `baseURL` could not be read.
    pub(crate) browser_setting_uses: Vec<BrowserSettingUse>,
}

impl PlaywrightNavigations {
    /// Adds the specs that open each URL through a page object, fixture or helper
    /// to dependents that were read from the spec files alone.
    pub fn add_route_dependents(
        &self,
        routes: &mut HashMap<String, Vec<PathBuf>>,
        all_tests: &[PathBuf],
    ) {
        let all_tests: HashSet<&PathBuf> = all_tests.iter().collect();
        for (test, url) in &self.opened {
            if !all_tests.contains(test) {
                continue;
            }
            let dependents = routes.entry(url.clone()).or_default();
            if let Err(index) = dependents.binary_search(test) {
                dependents.insert(index, test.clone());
            }
        }
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.limited.extend(other.limited);
        self.config_warnings.extend(other.config_warnings);
        self.uncertain_suites.extend(other.uncertain_suites);
        self.unread.extend(other.unread);
        self.opened.extend(other.opened);
        self.browser_setting_uses.extend(other.browser_setting_uses);
    }

    pub(crate) fn sort(&mut self) {
        self.unread.sort();
        self.unread.dedup();
        self.opened.sort();
        self.opened.dedup();
    }
}

/// A navigation a spec reaches but whose URL is not readable, or only in part.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UnreadNavigation {
    pub(crate) spec: PathBuf,
    pub(crate) file: PathBuf,
    pub(crate) helper: Option<String>,
    /// The `goto` call, or `None` when the whole file does not parse.
    pub(crate) line: Option<u32>,
    /// The pages and layouts the navigation can open without a link to them.
    pub(crate) pages: Arc<Vec<PathBuf>>,
}

impl PlaywrightNavigations {
    pub(crate) fn limit_diagnostics<'a>(
        &'a self,
        forward: Option<HashSet<&'a std::path::Path>>,
    ) -> impl Iterator<Item = crate::codebase::ts_resolver::TsConfigDiagnostic> + 'a {
        use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
        self.limited.iter()
            .filter(move |spec| forward.as_ref().is_none_or(|files| files.contains(spec.as_path())))
            .map(|spec| TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::PlaywrightNavigationLimit,
            file: Some(spec.clone()),
            config: None,
            line: None,
            detail: format!("Navigation analysis reached the {}-function limit. Route dependencies may be missing. Run this spec.", no_mistakes_playwright::navigation::FUNCTION_LIMIT),
            candidates: Vec::new(),
        })
    }
}

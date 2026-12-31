use super::config::SvelteKitConfig;
use crate::routes::Route;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SvelteRouteFileKind {
    PageComponent { reset: Option<String> },
    PageUniversal,
    PageServer,
    Endpoint,
    LayoutComponent { reset: Option<String> },
    LayoutUniversal,
    LayoutServer,
    Error,
}

impl SvelteRouteFileKind {
    pub fn is_page(&self) -> bool {
        matches!(
            self,
            Self::PageComponent { .. } | Self::PageUniversal | Self::PageServer
        )
    }
    pub fn is_endpoint(&self) -> bool {
        matches!(self, Self::Endpoint)
    }
    pub fn is_route_handler(&self) -> bool {
        self.is_page() || self.is_endpoint()
    }
    pub fn is_layout(&self) -> bool {
        matches!(
            self,
            Self::LayoutComponent { .. } | Self::LayoutUniversal | Self::LayoutServer
        )
    }
    pub fn is_component(&self) -> bool {
        matches!(
            self,
            Self::PageComponent { .. } | Self::LayoutComponent { .. } | Self::Error
        )
    }
}

pub fn classify_route_file(
    file_name: &str,
    config: &SvelteKitConfig,
) -> Option<SvelteRouteFileKind> {
    if !file_name.starts_with('+')
        || file_name.contains(".test.")
        || file_name.contains(".spec.")
        || file_name.contains(".stories.")
        || file_name.ends_with(".d.ts")
    {
        return None;
    }
    if let Some(ext) = config
        .component_extensions()
        .into_iter()
        .find(|ext| file_name.ends_with(ext))
    {
        let stem = &file_name[..file_name.len() - ext.len()];
        if stem == "+error" {
            return Some(SvelteRouteFileKind::Error);
        }
        if stem == "+page" {
            return Some(SvelteRouteFileKind::PageComponent { reset: None });
        }
        if let Some(reset) = stem.strip_prefix("+page@") {
            return valid_reset_name(reset).then(|| SvelteRouteFileKind::PageComponent {
                reset: Some(reset.to_string()),
            });
        }
        if stem == "+layout" {
            return Some(SvelteRouteFileKind::LayoutComponent { reset: None });
        }
        if let Some(reset) = stem.strip_prefix("+layout@") {
            return valid_reset_name(reset).then(|| SvelteRouteFileKind::LayoutComponent {
                reset: Some(reset.to_string()),
            });
        }
        return None;
    }
    if let Some(ext) = config
        .module_extensions()
        .into_iter()
        .find(|ext| file_name.ends_with(ext))
    {
        let stem = &file_name[..file_name.len() - ext.len()];
        return match stem {
            "+server" => Some(SvelteRouteFileKind::Endpoint),
            "+page" => Some(SvelteRouteFileKind::PageUniversal),
            "+page.server" => Some(SvelteRouteFileKind::PageServer),
            "+layout" => Some(SvelteRouteFileKind::LayoutUniversal),
            "+layout.server" => Some(SvelteRouteFileKind::LayoutServer),
            _ => None,
        };
    }
    None
}

fn valid_reset_name(reset: &str) -> bool {
    reset.is_empty() || !reset.contains('/')
}

pub fn path_to_route_pattern(relative_dir: &Path) -> String {
    let mut segments = Vec::new();
    for component in relative_dir.components() {
        let Component::Normal(os) = component else {
            continue;
        };
        let Some(seg) = os.to_str() else { continue };
        if is_group_segment(seg) {
            continue;
        }
        segments.push(translate_segment(seg));
    }
    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}

pub fn route_matchers(relative_dir: &Path) -> Vec<String> {
    let mut matchers = Vec::new();
    for component in relative_dir.components() {
        let Component::Normal(os) = component else {
            continue;
        };
        let Some(seg) = os.to_str() else { continue };
        if is_group_segment(seg) {
            continue;
        }
        collect_segment_matchers(seg, &mut matchers);
    }
    matchers.sort();
    matchers.dedup();
    matchers
}

pub fn collect_routes(
    routes_dir: &Path,
    config: &SvelteKitConfig,
    visible_paths: &[PathBuf],
    is_file: impl Fn(&Path) -> bool,
) -> Vec<Route> {
    let routes_dir = normalize_path(routes_dir);
    let mut routes: Vec<Route> = visible_paths
        .iter()
        .filter_map(|file| {
            let norm = normalize_path(file);
            let rel = norm.strip_prefix(&routes_dir).ok()?;
            if has_dot_dir(rel) {
                return None;
            }
            let name = rel.file_name()?.to_str()?;
            let kind = classify_route_file(name, config)?;
            if !kind.is_route_handler() || !is_file(file) {
                return None;
            }
            let parent = rel.parent().unwrap_or_else(|| Path::new(""));
            Some(Route {
                file: file.clone(),
                pattern: path_to_route_pattern(parent),
            })
        })
        .collect();
    routes.sort_by(|a, b| a.pattern.cmp(&b.pattern).then_with(|| a.file.cmp(&b.file)));
    routes
}

#[path = "routes_collect.rs"]
mod collect;
pub use collect::collect_all_route_files_under_root;
use collect::has_dot_dir;

#[path = "routes_segment.rs"]
mod segment;
use segment::{collect_segment_matchers, is_group_segment, translate_segment};

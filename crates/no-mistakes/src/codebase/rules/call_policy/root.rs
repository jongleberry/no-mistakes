use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::StringOrList;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FunctionSelector {
    pub(crate) file: String,
    pub(crate) symbol: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum Root {
    File(FileRoot),
    Module(ModuleRoot),
    Function(FunctionRoot),
    Vitest(CatalogRoot),
    Playwright(PlaywrightRoot),
    Glob(GlobRoot),
    Callback(CallbackRoot),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CallbackRoot {
    pub(crate) files: StringOrList,
    pub(crate) callback_of: CallbackSelector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CallbackSelector {
    pub(crate) global: String,
    pub(crate) argument: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileRoot {
    pub(crate) file: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModuleRoot {
    pub(crate) module: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FunctionRoot {
    pub(crate) function: FunctionSelector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CatalogRoot {
    pub(crate) vitest: CatalogSelector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlaywrightRoot {
    pub(crate) playwright: CatalogSelector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GlobRoot {
    pub(crate) glob: StringOrList,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum CatalogSelector {
    All(bool),
    Projects(Vec<String>),
}

pub(crate) fn catalog_names(selector: &CatalogSelector) -> Vec<String> {
    match selector {
        CatalogSelector::All(true) => Vec::new(),
        CatalogSelector::All(false) => unreachable!("validated options"),
        CatalogSelector::Projects(names) => names.clone(),
    }
}

pub(crate) fn validate_root_options(
    rule: &str,
    roots: &[Root],
    exclude_roots: Option<&StringOrList>,
) -> Result<()> {
    validate_roots_non_empty(rule, roots)?;
    if let Some(index) = roots.iter().position(|r| matches!(r, Root::Callback(_))) {
        let path = option("roots").index(index).key("callbackOf");
        let detail = "callbackOf is only supported by forbidden-calls";
        return Err(invalid(rule, path, detail));
    }
    validate_roots(rule, roots)?;
    validate_exclude_roots(rule, exclude_roots)
}

pub(crate) fn validate_roots_non_empty(rule: &str, roots: &[Root]) -> Result<()> {
    if roots.is_empty() {
        let detail = "each application requires at least one options.roots selector";
        return Err(invalid(rule, option("roots"), detail));
    }
    Ok(())
}

pub(crate) fn validate_exclude_roots(
    rule: &str,
    exclude_roots: Option<&StringOrList>,
) -> Result<()> {
    if let Some(exclude_roots) = exclude_roots {
        let patterns = exclude_roots.values();
        if patterns.is_empty() || patterns.iter().any(|pattern| pattern.trim().is_empty()) {
            let detail = "excludeRoots must contain non-empty glob patterns";
            return Err(invalid(rule, option("excludeRoots"), detail));
        }
    }
    Ok(())
}

pub(crate) fn validate_roots(rule: &str, roots: &[Root]) -> Result<()> {
    for (index, root) in roots.iter().enumerate() {
        let path = option("roots").index(index);
        match root {
            Root::Vitest(CatalogRoot { vitest }) => {
                validate_catalog(rule, path.key("vitest"), "vitest", vitest)?;
            }
            Root::Playwright(PlaywrightRoot { playwright }) => {
                validate_catalog(rule, path.key("playwright"), "playwright", playwright)?;
            }
            Root::Callback(selector) => {
                validate_glob(rule, path.clone().key("files"), &selector.files)?;
                if selector.callback_of.global.trim().is_empty() {
                    let path = path.key("callbackOf").key("global");
                    let detail = "callbackOf requires a non-empty global";
                    return Err(invalid(rule, path, detail));
                }
            }
            Root::Glob(GlobRoot { glob }) => validate_glob(rule, path.key("glob"), glob)?,
            Root::File(_) | Root::Module(_) | Root::Function(_) => {}
        }
    }
    Ok(())
}

fn validate_catalog(
    rule: &str,
    path: ConfigPath,
    runner: &str,
    selector: &CatalogSelector,
) -> Result<()> {
    let detail = match selector {
        CatalogSelector::All(false) => "must be true or a non-empty project list",
        CatalogSelector::Projects(names) if names.is_empty() => "project list must not be empty",
        CatalogSelector::All(true) | CatalogSelector::Projects(_) => return Ok(()),
    };
    Err(invalid(rule, path, format!("{runner} root {detail}")))
}

fn validate_glob(rule: &str, path: ConfigPath, glob: &StringOrList) -> Result<()> {
    let patterns = glob.values();
    if patterns.is_empty() || patterns.iter().any(String::is_empty) {
        let detail = "glob root must be a non-empty pattern or list";
        return Err(invalid(rule, path, detail));
    }
    Ok(())
}

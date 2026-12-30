use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::StringOrList;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use serde::Deserialize;

mod fields;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FunctionSelector {
    pub file: String,
    pub symbol: String,
}

#[derive(Debug, Deserialize)]
#[serde(try_from = "fields::RootFields")]
pub enum Root {
    File(FileRoot),
    Module(ModuleRoot),
    Function(FunctionRoot),
    Vitest(CatalogRoot),
    Playwright(PlaywrightRoot),
    Glob(GlobRoot),
    Callback(CallbackRoot),
}

#[derive(Debug)]
pub struct CallbackRoot {
    pub files: StringOrList,
    pub callback_of: CallbackSelector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackSelector {
    pub global: String,
    pub argument: usize,
}

#[derive(Debug)]
pub struct FileRoot {
    pub file: String,
}

#[derive(Debug)]
pub struct ModuleRoot {
    pub module: String,
}

#[derive(Debug)]
pub struct FunctionRoot {
    pub function: FunctionSelector,
}

#[derive(Debug)]
pub struct CatalogRoot {
    pub vitest: CatalogSelector,
}

#[derive(Debug)]
pub struct PlaywrightRoot {
    pub playwright: CatalogSelector,
}

#[derive(Debug)]
pub struct GlobRoot {
    pub glob: StringOrList,
}

#[derive(Debug)]
pub enum CatalogSelector {
    All(bool),
    Projects(Vec<String>),
}

no_mistakes_rule_kernel::option_shapes!(CatalogSelector, "true or a list of project names", boolean => All, list => Projects);

pub fn catalog_names(selector: &CatalogSelector) -> Vec<String> {
    match selector {
        CatalogSelector::All(true) => Vec::new(),
        CatalogSelector::All(false) => unreachable!("validated options"),
        CatalogSelector::Projects(names) => names.clone(),
    }
}

pub fn validate_root_options(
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

pub fn validate_roots_non_empty(rule: &str, roots: &[Root]) -> Result<()> {
    if roots.is_empty() {
        let detail = "each application requires at least one options.roots selector";
        return Err(invalid(rule, option("roots"), detail));
    }
    Ok(())
}

pub fn validate_exclude_roots(rule: &str, exclude_roots: Option<&StringOrList>) -> Result<()> {
    if let Some(exclude_roots) = exclude_roots {
        let patterns = exclude_roots.values();
        if patterns.is_empty() || patterns.iter().any(|pattern| pattern.trim().is_empty()) {
            let detail = "excludeRoots must contain non-empty glob patterns";
            return Err(invalid(rule, option("excludeRoots"), detail));
        }
    }
    Ok(())
}

pub fn validate_roots(rule: &str, roots: &[Root]) -> Result<()> {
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

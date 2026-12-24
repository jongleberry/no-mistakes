use super::FORBIDDEN_CALLS_RULE_ID as RULE_ID;
use crate::config::v2::schema::StringOrList;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::config::option_shapes::exactly_one;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FunctionSelector {
    pub(crate) file: String,
    pub(crate) symbol: String,
}

const ROOT_SHAPES: &str = "a root sets one of `glob`, `file`, `module`, `function`, `vitest` or `playwright`, or `callbackOf` with `files`";

#[derive(Debug, Deserialize)]
#[serde(try_from = "RootFields")]
pub(crate) enum Root {
    File(FileRoot),
    Module(ModuleRoot),
    Function(FunctionRoot),
    Vitest(CatalogRoot),
    Playwright(PlaywrightRoot),
    Glob(GlobRoot),
    Callback(CallbackRoot),
}

#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    expecting = "a mapping with one of `glob`, `file`, `module`, `function`, `vitest` or `playwright`, or `callbackOf` with `files`"
)]
struct RootFields {
    glob: Option<StringOrList>,
    file: Option<String>,
    module: Option<String>,
    function: Option<FunctionSelector>,
    vitest: Option<CatalogSelector>,
    playwright: Option<CatalogSelector>,
    callback_of: Option<CallbackSelector>,
    files: Option<StringOrList>,
}

impl TryFrom<RootFields> for Root {
    type Error = String;

    fn try_from(fields: RootFields) -> std::result::Result<Self, String> {
        let callback = match (fields.callback_of, fields.files) {
            (Some(callback_of), Some(files)) => {
                Some(Self::Callback(CallbackRoot { files, callback_of }))
            }
            (None, None) => None,
            (None, Some(_)) => return Err(format!("`files` needs `callbackOf`; {ROOT_SHAPES}")),
            (Some(_), None) => return Err(format!("`callbackOf` needs `files`; {ROOT_SHAPES}")),
        };
        let selectors = [
            fields.glob.map(|glob| Self::Glob(GlobRoot { glob })),
            fields.file.map(|file| Self::File(FileRoot { file })),
            fields
                .module
                .map(|module| Self::Module(ModuleRoot { module })),
            fields
                .function
                .map(|function| Self::Function(FunctionRoot { function })),
            fields
                .vitest
                .map(|vitest| Self::Vitest(CatalogRoot { vitest })),
            fields
                .playwright
                .map(|playwright| Self::Playwright(PlaywrightRoot { playwright })),
            callback,
        ];
        exactly_one(selectors, ROOT_SHAPES)
    }
}

#[derive(Debug)]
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

#[derive(Debug)]
pub(crate) struct FileRoot {
    pub(crate) file: String,
}

#[derive(Debug)]
pub(crate) struct ModuleRoot {
    pub(crate) module: String,
}

#[derive(Debug)]
pub(crate) struct FunctionRoot {
    pub(crate) function: FunctionSelector,
}

#[derive(Debug)]
pub(crate) struct CatalogRoot {
    pub(crate) vitest: CatalogSelector,
}

#[derive(Debug)]
pub(crate) struct PlaywrightRoot {
    pub(crate) playwright: CatalogSelector,
}

#[derive(Debug)]
pub(crate) struct GlobRoot {
    pub(crate) glob: StringOrList,
}

#[derive(Debug)]
pub(crate) enum CatalogSelector {
    All(bool),
    Projects(Vec<String>),
}

no_mistakes_rule_kernel::option_shapes!(CatalogSelector, "true or a list of project names", boolean => All, list => Projects);

pub(crate) fn catalog_names(selector: &CatalogSelector) -> Vec<String> {
    match selector {
        CatalogSelector::All(true) => Vec::new(),
        CatalogSelector::All(false) => unreachable!("validated options"),
        CatalogSelector::Projects(names) => names.clone(),
    }
}

pub(crate) fn validate_root_options(
    roots: &[Root],
    exclude_roots: Option<&StringOrList>,
) -> Result<()> {
    validate_roots_non_empty(roots)?;
    if roots.iter().any(|r| matches!(r, Root::Callback(_))) {
        bail!("callbackOf is only supported by forbidden-calls");
    }
    validate_roots(roots)?;
    validate_exclude_roots(exclude_roots)
}

pub(crate) fn validate_roots_non_empty(roots: &[Root]) -> Result<()> {
    if roots.is_empty() {
        bail!("{RULE_ID}: each application requires at least one options.roots selector");
    }
    Ok(())
}

pub(crate) fn validate_exclude_roots(exclude_roots: Option<&StringOrList>) -> Result<()> {
    if let Some(exclude_roots) = exclude_roots {
        let patterns = exclude_roots.values();
        if patterns.is_empty() || patterns.iter().any(|pattern| pattern.trim().is_empty()) {
            bail!("{RULE_ID}: excludeRoots must contain non-empty glob patterns");
        }
    }
    Ok(())
}

pub(crate) fn validate_roots(roots: &[Root]) -> Result<()> {
    for root in roots {
        match root {
            Root::Vitest(CatalogRoot {
                vitest: CatalogSelector::All(false),
            }) => bail!("{RULE_ID}: vitest root must be true or a non-empty project list"),
            Root::Vitest(CatalogRoot {
                vitest: CatalogSelector::Projects(names),
            }) if names.is_empty() => {
                bail!("{RULE_ID}: vitest root project list must not be empty")
            }
            Root::Playwright(PlaywrightRoot {
                playwright: CatalogSelector::All(false),
            }) => bail!("{RULE_ID}: playwright root must be true or a non-empty project list"),
            Root::Playwright(PlaywrightRoot {
                playwright: CatalogSelector::Projects(names),
            }) if names.is_empty() => {
                bail!("{RULE_ID}: playwright root project list must not be empty")
            }
            Root::Callback(selector) => {
                validate_glob(&selector.files)?;
                if selector.callback_of.global.trim().is_empty() {
                    bail!("{RULE_ID}: callbackOf requires a non-empty global");
                }
            }
            Root::Glob(GlobRoot { glob }) => validate_glob(glob)?,
            _ => {}
        }
    }
    Ok(())
}

fn validate_glob(glob: &StringOrList) -> Result<()> {
    let patterns = glob.values();
    if patterns.is_empty() || patterns.iter().any(String::is_empty) {
        bail!("{RULE_ID}: glob root must be a non-empty pattern or list");
    }
    Ok(())
}

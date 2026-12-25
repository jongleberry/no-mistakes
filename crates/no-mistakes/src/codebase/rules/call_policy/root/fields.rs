use super::{
    CallbackRoot, CallbackSelector, CatalogRoot, CatalogSelector, FileRoot, FunctionRoot,
    FunctionSelector, GlobRoot, ModuleRoot, PlaywrightRoot, Root,
};
use crate::config::v2::schema::StringOrList;
use no_mistakes_rule_kernel::config::option_shapes::{exactly_one, present};
use serde::Deserialize;

const ROOT_SHAPES: &str = "a root sets one of `glob`, `file`, `module`, `function`, `vitest` or `playwright`, or `callbackOf` with `files`";

/// Every field of a root, so that a wrong one is reported at its own path.
#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    expecting = "a mapping with one of `glob`, `file`, `module`, `function`, `vitest` or `playwright`, or `callbackOf` with `files`"
)]
pub(super) struct RootFields {
    #[serde(default, deserialize_with = "present")]
    glob: Option<StringOrList>,
    #[serde(default, deserialize_with = "present")]
    file: Option<String>,
    #[serde(default, deserialize_with = "present")]
    module: Option<String>,
    #[serde(default, deserialize_with = "present")]
    function: Option<FunctionSelector>,
    #[serde(default, deserialize_with = "present")]
    vitest: Option<CatalogSelector>,
    #[serde(default, deserialize_with = "present")]
    playwright: Option<CatalogSelector>,
    #[serde(default, deserialize_with = "present")]
    callback_of: Option<CallbackSelector>,
    #[serde(default, deserialize_with = "present")]
    files: Option<StringOrList>,
}

impl TryFrom<RootFields> for Root {
    type Error = String;

    fn try_from(fields: RootFields) -> Result<Self, String> {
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

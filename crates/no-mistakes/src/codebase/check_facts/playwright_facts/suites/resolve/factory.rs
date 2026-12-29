use super::super::layers::append_merged;
use super::{
    follow, CheckFileFacts, FileIdMap, Lookup, Path, ResolvedLayer, Scope, TestResolution, Value,
};

pub(super) fn value(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    path: &Path,
    imported: Option<(&str, &str)>,
    args: &Option<Vec<String>>,
    budget: &mut usize,
    outward: Vec<ResolvedLayer>,
) -> Option<Value> {
    let Some((specifier, imported)) = imported else {
        return Some(Value::UnknownTest);
    };
    if matches!(specifier, "@playwright/test" | "playwright/test") && imported == "mergeTests" {
        let Some(args) = args.as_ref().filter(|args| !args.is_empty()) else {
            return Some(Value::UnknownTest);
        };
        return merged_resolution(files, resolver, path, args, budget, outward);
    }
    (specifier == "msw/node" && imported == "setupServer").then_some(Value::Other)
}

fn merged_resolution(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    path: &Path,
    args: &[String],
    budget: &mut usize,
    outward: Vec<ResolvedLayer>,
) -> Option<Value> {
    let mut layers = Vec::new();
    for arg in args {
        let chain = match follow(files, resolver, path, arg, budget, Lookup::Registration) {
            Some(Value::Test(chain)) => chain,
            _ => return Some(Value::UnknownTest),
        };
        append_merged(&mut layers, &chain.layers);
    }
    layers.extend(TestResolution::outward(outward).layers);
    Some(Value::Test(TestResolution::forward(layers)))
}

pub(super) fn can_follow(lookup: Lookup<'_>, imported: Option<(&str, &str)>) -> bool {
    lookup != Lookup::Options
        && imported.is_some_and(|(module, _)| {
            !matches!(module, "msw/node" | "@playwright/test" | "playwright/test")
        })
}

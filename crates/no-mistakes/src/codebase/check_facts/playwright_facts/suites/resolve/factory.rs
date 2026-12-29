use super::super::layers::append_merged;
use super::{
    follow, CheckFileFacts, FileIdMap, Lookup, Path, PlaywrightModuleResolution, ResolvedLayer,
    TestResolution, Value,
};

pub(super) fn value(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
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
    resolver: &PlaywrightModuleResolution,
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

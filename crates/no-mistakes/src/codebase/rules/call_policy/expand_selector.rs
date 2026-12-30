fn expand_selector(
    input: &ExpandRequest<'_>,
    selector: &Root,
    exclude_roots: &GlobMatcher,
    skipped_unknown: &mut bool,
) -> Result<Option<CallRoot>> {
    match selector {
        Root::File(selector) => {
            let file = require_file(input.rule, input.root, &selector.file, "file root")?;
            if excludes_root(input.root, &file, exclude_roots) {
                return Ok(None);
            }
            reject_parse_error(input.rule, input.graph, input.root, &file)?;
            Ok(Some(CallRoot::File(file)))
        }
        Root::Module(selector) => {
            let file = require_file(input.rule, input.root, &selector.module, "module root")?;
            if excludes_root(input.root, &file, exclude_roots) {
                return Ok(None);
            }
            reject_parse_error(input.rule, input.graph, input.root, &file)?;
            Ok(Some(CallRoot::Module(file)))
        }
        Root::Function(selector) => {
            let file = require_file(
                input.rule,
                input.root,
                &selector.function.file,
                "function root",
            )?;
            if excludes_root(input.root, &file, exclude_roots) {
                return Ok(None);
            }
            reject_parse_error(input.rule, input.graph, input.root, &file)?;
            Ok(Some(CallRoot::Function {
                file,
                symbol: selector.function.symbol.clone(),
            }))
        }
        Root::Vitest(selector) => {
            let catalog = input.vitest.context(format!(
                "{} Vitest roots require a prepared Vitest project catalog",
                input.rule
            ))?;
            let (files, unknown) = catalog.matching_files(
                input.root,
                &catalog_names(&selector.vitest),
                input.graph_files,
            )?;
            if files.is_empty() && unknown {
                *skipped_unknown = true;
                return Ok(None);
            }
            collection_root(input, files, "Vitest root matched no files", exclude_roots)
        }
        Root::Playwright(PlaywrightRoot { playwright }) => {
            let catalog = input.playwright.context(format!(
                "{} Playwright roots require a prepared Playwright project catalog",
                input.rule
            ))?;
            let (files, unknown) = catalog.matching_files(
                input.root,
                &catalog_names(playwright),
                input.graph_files,
            )?;
            if files.is_empty() && unknown {
                *skipped_unknown = true;
                return Ok(None);
            }
            collection_root(
                input,
                files,
                "Playwright root matched no files",
                exclude_roots,
            )
        }
        Root::Callback(super::root::CallbackRoot { files: glob, .. })
        | Root::Glob(super::root::GlobRoot { glob }) => {
            let patterns = glob.values();
            let mut files = super::super::matching_files(
                input.root,
                &patterns,
                input.graph_files,
                input.target_roots,
            )?;
            files.sort();
            files.dedup();
            collection_root(input, files, "glob root matched no files", exclude_roots)
        }
    }
}

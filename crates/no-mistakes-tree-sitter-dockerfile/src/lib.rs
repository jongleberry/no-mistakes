use tree_sitter_language::LanguageFn;

extern "C" {
    fn tree_sitter_dockerfile() -> *const ();
}

/// The tree-sitter [`LanguageFn`] for the vendored Dockerfile grammar.
pub const LANGUAGE: LanguageFn = {
    // SAFETY: `tree_sitter_dockerfile` is compiled from the vendored
    // `camdencheek/tree-sitter-dockerfile` grammar in `build.rs` and returns
    // a static `TSLanguage` pointer valid for the lifetime of the process.
    unsafe { LanguageFn::from_raw(tree_sitter_dockerfile) }
};

#[cfg(test)]
mod tests;

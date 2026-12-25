use super::conditional::conditional;
use super::module_attributes::{cfg_test, product_item};
use super::{imports, libtest, macros, Parsed};
use syn::visit::Visit;

pub(in super::super) fn project(syntax: &syn::File) -> Parsed {
    let mut parsed = Parsed {
        test_only: syntax.attrs.iter().any(cfg_test),
        conditional: conditional(&syntax.attrs),
        has_product_code: syntax.items.iter().any(product_item),
        glob: imports::globs(syntax.items.iter()),
        directories: vec![Default::default()],
        ..Parsed::default()
    };
    parsed.visit_file(syntax);
    libtest::record_names(&mut parsed, syntax);
    macros::check_shadowing(&mut parsed);
    parsed.finish_names();
    parsed
}

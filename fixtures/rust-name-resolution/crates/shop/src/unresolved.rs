// None of these names resolves to a file in the workspace.
use crate::catalog::NotDeclared;
use missing_crate::Item;
use std::path::Path;

fn read(path: &Path) {
    let _ = price_of(1);
    generate!(Item, price_of);
}

// The build writes this file, so the repository does not hold it.
include!("generated_rates.rs");

use super::CheckFactMap;
use crate::codebase::check_facts::CheckFileFacts;
use std::{path::Path, sync::Arc};

#[test]
fn releases_private_indexes_and_leaves_shared_views_and_imports_intact() {
    let mut facts = CheckFactMap::default();
    let mut file = CheckFileFacts::default();
    let ts = Arc::get_mut(&mut file.ts).unwrap();
    ts.erased_references.push(3);
    ts.eager_require_specifiers.push("pg".into());
    let file = Arc::new(file);
    let key = Path::new("consumer.ts");
    facts.ts.insert(key.to_owned(), Arc::clone(&file));
    facts.release_before_postgres();
    assert!(Arc::ptr_eq(&file, facts.ts.get(key).unwrap()));
    let other = Arc::clone(&file.ts);
    drop(file);
    facts.release_before_postgres();
    assert_eq!(other.erased_references, [3]);
    assert!(Arc::ptr_eq(&other, &facts.ts.get(key).unwrap().ts));
    drop(other);
    facts.release_before_postgres();
    let ts = &facts.ts.get(key).unwrap().ts;
    assert!(ts.erased_references.is_empty());
    assert_eq!(ts.eager_require_specifiers, ["pg"]);
}

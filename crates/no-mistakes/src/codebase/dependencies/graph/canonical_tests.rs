use super::insert_first_sorted_alias;
use std::path::PathBuf;

#[test]
fn alias_choice_is_byte_ordered_whatever_the_insertion_order() {
    let first = PathBuf::from("/r/lib-alt.ts");
    let second = PathBuf::from("/r/lib/main.ts");
    let target = PathBuf::from("/r/hidden/shared.ts");
    for order in [[&first, &second], [&second, &first]] {
        let map = dashmap::DashMap::new();
        for alias in order {
            insert_first_sorted_alias(&map, target.clone(), alias.clone());
        }
        assert_eq!(*map.get(&target).unwrap(), first);
    }
}

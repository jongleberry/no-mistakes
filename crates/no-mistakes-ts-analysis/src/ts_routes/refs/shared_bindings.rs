// Scopes clone the binding sets. These write to a shared set only when the write
// changes it, so a scope that changes nothing copies nothing.

fn insert_shared<T: Clone + Eq + std::hash::Hash>(set: &mut Rc<HashSet<T>>, value: T) {
    if !set.contains(&value) {
        Rc::make_mut(set).insert(value);
    }
}

fn remove_shared<T>(set: &mut Rc<HashSet<T>>, value: &str)
where
    T: Clone + Eq + std::hash::Hash + std::borrow::Borrow<str>,
{
    if set.contains(value) {
        Rc::make_mut(set).remove(value);
    }
}

fn insert_shared_alias(aliases: &mut Rc<HashMap<String, String>>, name: String, target: String) {
    if aliases.get(&name) != Some(&target) {
        Rc::make_mut(aliases).insert(name, target);
    }
}

fn remove_shared_alias(aliases: &mut Rc<HashMap<String, String>>, name: &str) {
    if aliases.contains_key(name) {
        Rc::make_mut(aliases).remove(name);
    }
}

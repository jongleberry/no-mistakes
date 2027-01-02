use super::super::BoundFilter;
use super::val::{Path, Text, Val};
use super::Machine;

impl Machine<'_> {
    /// Each branch owns its array snapshots. Only the new length can enter
    /// SQL. The value itself travels with the returned object as bound data.
    pub(super) fn bound_filter(&mut self, filter: &BoundFilter, path: Path) -> Option<Vec<Path>> {
        let mut out = Vec::new();
        for (path, taken) in self.test(&filter.test, path)? {
            if !taken {
                out.push(path);
                continue;
            }
            for (mut path, value) in self.eval(&filter.value, path)? {
                let count = push(&mut path, &filter.values, value)?;
                let position = self.plain_text(&count.to_string(), filter.length)?;
                let prov = self.weave(&filter.pieces, vec![position])?;
                let item = Val::Str(Text {
                    value: prov.sql.clone(),
                    prov: Some(prov),
                });
                push(&mut path, &filter.filters, item)?;
                out.push(path);
            }
        }
        Some(out)
    }
}

fn push(path: &mut Path, name: &str, item: Val) -> Option<usize> {
    let Val::Arr(previous) = path.lookup(name)? else {
        return None;
    };
    let mut items = previous.to_vec();
    items.push(item);
    let count = items.len();
    path.bind(name, Val::Arr(items.into()));
    Some(count)
}

use super::{syntax, FxHashMap, FxHashSet, Path};

#[derive(Default)]
pub(super) struct Target<'a> {
    definitions: FxHashSet<&'static str>,
    calls: Vec<(&'a Path, &'static str, usize)>,
}

impl<'a> Target<'a> {
    pub(super) fn record(&mut self, file: &'a Path, source: &syntax::Parsed) {
        for &name in syntax::macros::FORMATTING {
            if source
                .macro_defs
                .iter()
                .any(|definition| definition == name)
            {
                self.definitions.insert(name);
            }
            if let Some(&line) = source.macro_names.get(name) {
                self.calls.push((file, name, line));
            }
        }
    }

    pub(super) fn finish(self, shadowed: &mut FxHashMap<&'a Path, usize>) {
        for (file, name, line) in self.calls {
            if self.definitions.contains(name) {
                let first = shadowed.entry(file).or_insert(line);
                *first = (*first).min(line);
            }
        }
    }
}

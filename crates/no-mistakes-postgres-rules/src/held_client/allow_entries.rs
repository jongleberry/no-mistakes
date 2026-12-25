//! Which `allowModules` entries a call uses.
use super::options::CompiledOptions;

impl CompiledOptions {
    /// The `allowModules` entries that name `module`, each with whether it takes the
    /// module out of the external modules.
    pub fn allow_entries<'a>(
        &'a self,
        module: &'a str,
    ) -> impl Iterator<Item = (usize, bool)> + 'a {
        self.allow_modules
            .iter()
            .zip(&self.exempt_external_modules)
            .enumerate()
            .filter(move |(_, (entry, _))| *entry == module)
            .map(|(index, (_, exempt))| (index, exempt.is_some()))
    }
}

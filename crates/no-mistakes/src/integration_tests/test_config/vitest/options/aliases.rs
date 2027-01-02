// First match wins. Put test aliases before resolve aliases and later mergeConfig parts first.
pub(super) fn combined_aliases(
    preferred: RuntimeAliases,
    fallback: RuntimeAliases,
) -> RuntimeAliases {
    use RuntimeAliases::{Absent, Unknown, Vite};
    match (preferred, fallback) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Absent, aliases) | (aliases, Absent) => aliases,
        (Vite(mut aliases), Vite(other)) => {
            aliases.extend(other);
            Vite(aliases)
        }
    }
}

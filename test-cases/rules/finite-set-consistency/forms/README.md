# Declaration forms

`known.yml` reads forms that the rule can resolve. Each set equals `PLAIN`, so
the check is clean. `known-stale.yml` compares the same sets with a shorter
list, so each one is a true finding. `unknown.yml` reads forms whose members the
file does not state.

`helpers.yml` and `helpers-stale.yml` do the same for a literal inside a helper of
the same file that only returns its argument. `helpers-unknown.yml` reads
helpers whose result the file does not state, and a file type that is not read.

`missing.yml` names a declaration that does not exist. That is an empty set, so
only the entry with `minSize` is a finding.

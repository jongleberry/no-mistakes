# Directives that lead nowhere (Dart)

Each folder is one package with one case. Its `lib/<folder>.dart` uses `Store`,
which `core/lib/store.dart` declares, and `test/<folder>_test.dart` uses that
file. None of the packages from the second list has a link to `core`, and nothing
proves that it does not need one.

The analysis can judge these:

- `direct` imports `core`.
- `external` imports a package that is not in the repository.
- `platform` has a conditional import, and both files are links.
- `generated` has a part that is missing. A part cannot import anything itself,
  so it hides no dependency.

It cannot judge these:

- `unreadable`: the import is not valid Dart.
- `missing_file`: the import names a file that is not there.
- `unlisted`: the import names a package that the config does not list.
- `no_pubspec` and `no_name`: the imported package, `legacy` or `nameless`, has
  no `pubspec.yaml`, or one without a name.
- `same_name`: `twin_a` and `twin_b` have the same package name.
- `lost_part`: a part of a library that no file declares.
- `broken_export`: the imported file exports a file that is not there.

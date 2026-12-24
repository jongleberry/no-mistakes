# Dart imports of files that Git ignores

`.gitignore.fixture` becomes `.gitignore` in a copy of this folder. It ignores
the generated files in `app/lib`, `app/build` and `other`.

- Three files import from `app/lib/l10n`, so one message covers them.
- One file imports `app/lib/firebase_options.dart`.
- `gone.dart` is not there, `app/build` is never read, and the package `other`
  is not listed. Including these files is not enough, so the message does not
  say that Git ignores them.
- `kept.dart` matches the ignore pattern, but the test adds it to Git.

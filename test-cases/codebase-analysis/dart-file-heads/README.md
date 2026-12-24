# What can stand above and between Dart directives

Each file in `app/lib` uses `Store` from `core`, and the import of it stands
below something that is not a directive: a doc comment in each of its forms, a
banner, a license, annotations, or the first line of a script. In `between.dart`
the comment is between two imports, and `between_part.dart` has one above its
`part of`. `functions.dart` has functions with the names `part` and `export`,
which are not directives.

The rule forbids `core` in `app`, so each of these files is a finding.

# Unrelated names (Dart)

`orders` and `mailer` do not import each other, but both have `lib/store.dart`
with a `Store` and `test/helpers.dart`. `shared` passes `Money` on through two
exports that form a cycle, and `orders/lib/cart.dart` is a library of three
files. `apps` is one configured folder with a `pubspec.yaml` in each folder
below it, two of which have the same package name. The `pubspec.yaml` of `tools`
is above the configured folder.

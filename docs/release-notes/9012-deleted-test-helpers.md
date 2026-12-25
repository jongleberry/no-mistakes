---
section: test-plans
---

### `tests plan` covers deleted test helpers in PHP, Java, Kotlin, Elixir and Dart

`tests plan` for PHP, Java, Kotlin, Elixir and Dart can now select more tests
too. A helper that a diff deletes from a test folder, such as
`src/test/java/com/example/shop/CartFixtures.java`, runs the tests of its
package. It used to select nothing. In these languages and in Python, the plan
also lists the helper in `unaccounted_changed_files`, unless it has every test of
every configured package. `unaccountedChangedFilesFallback` therefore runs
the tests of the other packages too, now also for a helper deleted from a
top-level `tests/` in Python and PHP. A deleted Dart `*_test.mocks.dart` file
causes no fallback. The
[saved example](../../test-cases/codebase-analysis/deleted-test-helpers/fixture)
has two packages per language.

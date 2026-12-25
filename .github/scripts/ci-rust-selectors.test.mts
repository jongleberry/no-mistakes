// no-mistakes-disable-file test-correspondence -- loads other test files into one process; it has no source module of its own.
// ci-suite: rust-selectors
// One process for the selector tests, so they share one scan of the workspace. CI runs this file in its
// own step. The header here and in each imported file keeps the default glob from running them again.
import "./rust-crate-scope.test.mts";
import "./rust-input-scope.test.mts";
import "./rust-pr-scope.test.mts";

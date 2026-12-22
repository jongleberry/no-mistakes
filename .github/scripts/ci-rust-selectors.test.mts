// One process for the selector tests, so they share one scan of the workspace. The `ci-suite` header
// in each imported file keeps the runner's glob from running it a second time.
import "./rust-crate-scope.test.mts";
import "./rust-input-scope.test.mts";
import "./rust-pr-scope.test.mts";

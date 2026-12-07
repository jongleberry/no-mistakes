export type TestNoUnfailableAssertionCode =
  | "defined-by-type"
  | "same-value"
  | "truthy-by-type"
  | "non-negative-bound"
  | "nullish-membership"
  | "nullish-disjunction"
  | "render-container-in-document"
  | "null-returning-query"
  | "throwing-query"
  | "unanalyzable"
  | "discarded-locator"
  | "defined-then-deref";

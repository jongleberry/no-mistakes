export type TestNoUnfailableAssertionCode =
  | "defined-by-type"
  | "same-value"
  | "truthy-by-type"
  | "non-negative-bound"
  | "nullish-membership"
  | "nullish-disjunction"
  | "throwing-query"
  | "unanalyzable"
  | "discarded-locator"
  | "defined-then-deref";

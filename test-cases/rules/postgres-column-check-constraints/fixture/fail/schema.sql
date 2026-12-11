CREATE TABLE metrics (
  ge_count integer,
  reverse_count integer,
  gt_count integer,
  and_count integer,
  nested_count integer,
  or_count integer,
  not_count integer,
  wrong_count integer,
  negative_count integer,
  missing_count integer,
  unvalidated_count integer,
  cast_count integer,
  quoted_count integer,
  case_count integer,
  broken_count integer,
  null_count integer,
  other integer,
  text_count text,
  ignored bigint,
  small_count smallint,
  big_count bigint,
  alias_count int8,
  int_count int,
  "CASE_count" integer,
  upper_count integer,
  wrong_case_count integer,
  malformed_count integer,
  trailing_count integer,
  no_inherit_count integer,
  not_enforced_count integer,
  invalid_token_count integer,
  not_check_count integer,
  string_count integer,
  function_count integer,
  overflow_count integer,
  eq_count integer,
  catalog_gt_count bigint,
  catalog_reverse_count bigint,
  text_cast_count bigint,
  positive_count integer,
  strict_count integer,
  reverse_strict_count integer,
  constant_count integer,
  negative_equal_count integer,
  weak_strict_count integer,
  weak_reverse_count integer,
  "Needs_count" integer
);

CREATE TABLE unselected (
  name text
);

ALTER TABLE metrics ADD CONSTRAINT ge_count CHECK (ge_count >= 0);
ALTER TABLE metrics ADD CONSTRAINT reverse_count CHECK (0 <= reverse_count);
ALTER TABLE metrics ADD CONSTRAINT gt_count CHECK (gt_count > -1);
ALTER TABLE metrics ADD CONSTRAINT and_count CHECK (and_count >= 0 AND other > 2);
ALTER TABLE metrics ADD CONSTRAINT nested_count CHECK ((other > 2 OR other IS NULL) AND (nested_count > -1));
ALTER TABLE metrics ADD CONSTRAINT or_count CHECK (or_count >= 0 OR other > 2);
ALTER TABLE metrics ADD CONSTRAINT not_count CHECK (NOT (not_count >= 0));
ALTER TABLE metrics ADD CONSTRAINT wrong_count CHECK (other >= 0);
ALTER TABLE metrics ADD CONSTRAINT negative_count CHECK (negative_count >= -1);
ALTER TABLE metrics ADD CONSTRAINT unvalidated_count CHECK (unvalidated_count >= 0) NOT VALID;
ALTER TABLE metrics ADD CONSTRAINT cast_count CHECK (cast_count::smallint >= 0);
ALTER TABLE metrics ADD CONSTRAINT quoted_count CHECK ("quoted_count" >= 0);
ALTER TABLE metrics ADD CONSTRAINT case_count CHECK ("CASE_count" >= 0);
ALTER TABLE metrics ADD CONSTRAINT null_count CHECK (null_count >= 0 OR null_count IS NULL);
ALTER TABLE metrics ADD CONSTRAINT upper_count CHECK (UPPER_COUNT >= 0);
ALTER TABLE metrics ADD CONSTRAINT no_inherit_count CHECK (no_inherit_count >= 0) NO INHERIT;
ALTER TABLE metrics ADD CONSTRAINT string_count CHECK (string_count >= '0');
ALTER TABLE metrics ADD CONSTRAINT function_count CHECK (abs(function_count) >= 0);
ALTER TABLE metrics ADD CONSTRAINT overflow_count CHECK (overflow_count > -999999999999999999999999999999999);
ALTER TABLE metrics ADD CONSTRAINT eq_count CHECK (eq_count = 0);
ALTER TABLE metrics ADD CONSTRAINT catalog_gt_count CHECK (catalog_gt_count > '-1'::integer);
ALTER TABLE metrics ADD CONSTRAINT catalog_reverse_count CHECK (0::bigint <= catalog_reverse_count);
ALTER TABLE metrics ADD CONSTRAINT text_cast_count CHECK (text_cast_count::text >= '0'::text);
ALTER TABLE metrics ADD CONSTRAINT positive_count CHECK (positive_count >= 3);
ALTER TABLE metrics ADD CONSTRAINT strict_count CHECK (strict_count > 0);
ALTER TABLE metrics ADD CONSTRAINT reverse_strict_count CHECK (-1 < reverse_strict_count);
ALTER TABLE metrics ADD CONSTRAINT constant_count CHECK (0 = constant_count);
ALTER TABLE metrics ADD CONSTRAINT negative_equal_count CHECK (negative_equal_count = -1);
ALTER TABLE metrics ADD CONSTRAINT weak_strict_count CHECK (weak_strict_count > -2);
ALTER TABLE metrics ADD CONSTRAINT weak_reverse_count CHECK (-1 <= weak_reverse_count);
ALTER TABLE unselected ADD CONSTRAINT "check" CHECK (length(name) > 0);

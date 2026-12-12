CREATE TABLE metrics (
  ge_count integer,
  reverse_count integer,
  gt_count integer,
  and_count integer,
  nested_count integer,
  quoted_count integer,
  "CASE_count" integer,
  upper_count integer,
  catalog_gt_count bigint,
  catalog_reverse_count bigint,
  positive_count integer,
  eq_count integer,
  strict_count integer,
  reverse_strict_count integer,
  constant_count integer,
  no_inherit_count integer,
  other integer,
  text_count text
);

ALTER TABLE metrics ADD CONSTRAINT ge_count CHECK (ge_count >= 0);
ALTER TABLE metrics ADD CONSTRAINT reverse_count CHECK (0 <= reverse_count);
ALTER TABLE metrics ADD CONSTRAINT gt_count CHECK (gt_count > -1);
ALTER TABLE metrics ADD CONSTRAINT and_count CHECK (and_count >= 0 AND other > 2);
ALTER TABLE metrics ADD CONSTRAINT nested_count CHECK ((other > 2 OR other IS NULL) AND (nested_count > -1));
ALTER TABLE metrics ADD CONSTRAINT quoted_count CHECK ("quoted_count" >= 0);
ALTER TABLE metrics ADD CONSTRAINT "CASE_count" CHECK ("CASE_count" >= 0);
ALTER TABLE metrics ADD CONSTRAINT upper_count CHECK (UPPER_COUNT >= 0);
ALTER TABLE metrics ADD CONSTRAINT catalog_gt_count CHECK (catalog_gt_count > '-1'::integer);
ALTER TABLE metrics ADD CONSTRAINT catalog_reverse_count CHECK (0::bigint <= catalog_reverse_count);
ALTER TABLE metrics ADD CONSTRAINT positive_count CHECK (positive_count >= 3);
ALTER TABLE metrics ADD CONSTRAINT eq_count CHECK (eq_count = 0);
ALTER TABLE metrics ADD CONSTRAINT strict_count CHECK (strict_count > 0);
ALTER TABLE metrics ADD CONSTRAINT reverse_strict_count CHECK (-1 < reverse_strict_count);
ALTER TABLE metrics ADD CONSTRAINT constant_count CHECK (0 = constant_count);
ALTER TABLE metrics ADD CONSTRAINT no_inherit_count CHECK (no_inherit_count >= 0) NO INHERIT;

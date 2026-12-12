CREATE TABLE metrics (
  nullable_count integer,
  paired_count integer,
  strong_count integer,
  bounded_or_count integer,
  nested_count integer,
  null_only_count integer,
  "Quoted_count" integer,
  joint_left_count integer,
  and_count integer,
  unsafe_count integer,
  wrong_null_count integer,
  unknown_count integer,
  weak_or_count integer,
  nested_unsafe_count integer,
  nonnull_count integer,
  unvalidated_or_count integer,
  joint_right_count integer,
  other integer
);

ALTER TABLE metrics ADD CONSTRAINT nullable_count CHECK ((nullable_count IS NULL) OR (nullable_count >= 0));
ALTER TABLE metrics ADD CONSTRAINT paired_count CHECK (((other IS NULL) AND (paired_count IS NULL)) OR ((other IS NOT NULL) AND (paired_count IS NOT NULL) AND (paired_count >= 0)));
ALTER TABLE metrics ADD CONSTRAINT strong_count CHECK (strong_count > 1);
ALTER TABLE metrics ADD CONSTRAINT bounded_or_count CHECK ((bounded_or_count >= 0 AND other > 0) OR (bounded_or_count > 1 AND other <= 0));
ALTER TABLE metrics ADD CONSTRAINT nested_count CHECK ((nested_count IS NULL) OR ((nested_count >= 0) AND (other > 0 OR other IS NULL)));
ALTER TABLE metrics ADD CONSTRAINT null_only_count CHECK (null_only_count IS NULL);
ALTER TABLE metrics ADD CONSTRAINT "Quoted_count" CHECK (("Quoted_count" IS NULL) OR ("Quoted_count" >= 0));
ALTER TABLE metrics ADD CONSTRAINT joint_left_count CHECK ((joint_left_count >= 0 AND joint_right_count >= 0) OR (joint_left_count IS NULL AND joint_right_count >= 1));
ALTER TABLE metrics ADD CONSTRAINT and_count CHECK (((and_count IS NULL) OR (and_count >= 0)) AND other > 0);
ALTER TABLE metrics ADD CONSTRAINT unsafe_count CHECK ((unsafe_count >= 0) OR (other > 0));
ALTER TABLE metrics ADD CONSTRAINT wrong_null_count CHECK ((wrong_null_count >= 0) OR (other IS NULL));
ALTER TABLE metrics ADD CONSTRAINT unknown_count CHECK ((unknown_count >= 0) OR NULL);
ALTER TABLE metrics ADD CONSTRAINT weak_or_count CHECK ((weak_or_count >= 0) OR (weak_or_count >= -1));
ALTER TABLE metrics ADD CONSTRAINT nested_unsafe_count CHECK ((nested_unsafe_count IS NULL) OR ((nested_unsafe_count >= 0) OR (other > 0)));
ALTER TABLE metrics ADD CONSTRAINT nonnull_count CHECK (nonnull_count IS NOT NULL);
ALTER TABLE metrics ADD CONSTRAINT unvalidated_or_count CHECK ((unvalidated_or_count IS NULL) OR (unvalidated_or_count >= 0)) NOT VALID;

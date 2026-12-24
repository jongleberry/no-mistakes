CREATE TABLE metrics (
  bounded_count integer,
  positive_count integer,
  optional_count integer,
  both_count integer,
  negative_count integer,
  negated_count integer,
  column_bound_count integer,
  upper_count integer,
  weak_or_count integer,
  other integer
);

ALTER TABLE metrics ADD CONSTRAINT bounded_count CHECK (bounded_count BETWEEN 0 AND 100);
ALTER TABLE metrics ADD CONSTRAINT positive_count CHECK ((positive_count) BETWEEN 1 AND other);
ALTER TABLE metrics ADD CONSTRAINT optional_count CHECK (optional_count IS NULL OR optional_count BETWEEN 0 AND 100);
ALTER TABLE metrics ADD CONSTRAINT both_count CHECK (other > 0 AND both_count BETWEEN 0 AND 100);
ALTER TABLE metrics ADD CONSTRAINT negative_count CHECK (negative_count BETWEEN -5 AND 100);
ALTER TABLE metrics ADD CONSTRAINT negated_count CHECK (negated_count NOT BETWEEN 0 AND 100);
ALTER TABLE metrics ADD CONSTRAINT column_bound_count CHECK (column_bound_count BETWEEN other AND 100);
ALTER TABLE metrics ADD CONSTRAINT upper_count CHECK (5 BETWEEN 0 AND upper_count);
ALTER TABLE metrics ADD CONSTRAINT weak_or_count CHECK (weak_or_count BETWEEN 0 AND 100 OR other > 0);

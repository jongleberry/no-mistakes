CREATE TABLE copy_left (shared integer DEFAULT 2, left_value text);
CREATE TABLE copy_right (shared integer DEFAULT 3, right_value text NOT NULL);
CREATE TABLE copy_third (third_value text);
CREATE TABLE copy_combined (
  prefix text,
  LIKE copy_left,
  LIKE copy_third,
  suffix text
);
CREATE TABLE multi_parent (
  shared integer DEFAULT 5,
  LIKE copy_third
) INHERITS (copy_left, copy_right);
CREATE TABLE combined_inheritance (LIKE copy_right INCLUDING DEFAULTS) INHERITS (copy_left);
CREATE TABLE opaque_copy (LIKE external_copy.baseline INCLUDING INDEXES);
CREATE TABLE opaque_parent () INHERITS (external_copy.baseline);

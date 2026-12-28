CREATE TABLE expr_ops (a text);
CREATE UNIQUE INDEX expr_ops_a ON expr_ops (LOWER(a)) WHERE a IS NOT NULL;
CREATE INDEX expr_ops_z ON expr_ops (LOWER(a) text_pattern_ops) WHERE a IS NOT NULL;

CREATE TABLE second_ops (a text, b text);
CREATE INDEX second_ops_a ON second_ops (LOWER(a), b);
CREATE INDEX second_ops_z ON second_ops (LOWER(a), b text_pattern_ops);

CREATE TABLE mixed_sort (a text, b text);
CREATE INDEX mixed_sort_a ON mixed_sort (LOWER(a), b);
CREATE INDEX mixed_sort_z ON mixed_sort (LOWER(a) DESC, b);

CREATE TABLE plain_ops (email text);
CREATE INDEX plain_ops_a ON plain_ops (email);
CREATE INDEX plain_ops_z ON plain_ops (email text_pattern_ops);

CREATE TABLE collated (a text);
CREATE INDEX collated_a ON collated (UPPER(a));
CREATE INDEX collated_z ON collated (UPPER(a) COLLATE "C");

CREATE TABLE matching (a text);
CREATE INDEX matching_a ON matching (LOWER(a));
CREATE INDEX matching_z ON matching (LOWER(a));

CREATE TABLE null_mismatch (a text);
CREATE INDEX null_mismatch_a ON null_mismatch (LOWER(a));
CREATE INDEX null_mismatch_z ON null_mismatch (LOWER(a) NULLS FIRST);

CREATE TABLE backward (a text);
CREATE UNIQUE INDEX backward_a ON backward (LOWER(a));
CREATE INDEX backward_z ON backward (LOWER(a) DESC);

CREATE TABLE wrong_nulls (a text);
CREATE UNIQUE INDEX wrong_nulls_a ON wrong_nulls (LOWER(a));
CREATE INDEX wrong_nulls_z ON wrong_nulls (LOWER(a) DESC NULLS LAST);

CREATE TABLE plain_sort (a text);
CREATE INDEX plain_sort_a ON plain_sort (LOWER(a));
CREATE INDEX plain_sort_z ON plain_sort (LOWER(a) DESC);

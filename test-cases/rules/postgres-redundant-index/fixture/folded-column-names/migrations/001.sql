CREATE TABLE cols (a int, b int);
CREATE INDEX col_folded_a ON cols (A);
CREATE INDEX col_folded_a_b ON cols (a, b);
CREATE TABLE quoted_cols ("A" int, a int, b int);
CREATE INDEX col_quoted_a ON quoted_cols ("A");
CREATE INDEX col_quoted_a_b ON quoted_cols (a, b);
CREATE TABLE inc_cols (a int, b int, c int);
CREATE INDEX col_include_folded ON inc_cols (a) INCLUDE (B);
CREATE INDEX col_include_cover ON inc_cols (a, c) INCLUDE (b);

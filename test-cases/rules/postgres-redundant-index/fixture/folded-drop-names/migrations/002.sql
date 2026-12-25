CREATE TABLE folded (a int, b int);
CREATE INDEX drop_table_a ON Folded (a);
CREATE INDEX drop_table_a_b ON folded (a, b);

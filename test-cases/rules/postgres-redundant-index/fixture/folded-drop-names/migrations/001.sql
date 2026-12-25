CREATE TABLE events (a int, b int);
CREATE INDEX drop_case_a ON events (a);
CREATE INDEX drop_case_a_b ON events (a, b);
DROP INDEX Drop_Case_A;

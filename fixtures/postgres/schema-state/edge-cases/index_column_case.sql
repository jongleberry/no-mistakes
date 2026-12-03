CREATE TABLE index_case (ID integer, "ID" integer, PRIMARY KEY (ID), UNIQUE ("ID"));
CREATE INDEX index_case_both_idx ON index_case (ID, "ID");

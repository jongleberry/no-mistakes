CREATE SCHEMA partition_attach_review;
CREATE TABLE partition_attach_review.parent_table (id integer) PARTITION BY RANGE (id);
CREATE INDEX parent_idx ON partition_attach_review.parent_table (id);
CREATE TABLE partition_attach_review.branch_table (id integer) PARTITION BY RANGE (id);
CREATE TABLE partition_attach_review.leaf_table PARTITION OF partition_attach_review.branch_table DEFAULT;
CREATE INDEX branch_pending ON ONLY partition_attach_review.branch_table (id);
ALTER TABLE partition_attach_review.parent_table ATTACH PARTITION partition_attach_review.branch_table DEFAULT;

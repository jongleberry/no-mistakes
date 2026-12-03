CREATE SCHEMA partition_index_review;
CREATE TABLE partition_index_review.root_table (id integer) PARTITION BY RANGE (id);
CREATE TABLE partition_index_review.middle_table
    PARTITION OF partition_index_review.root_table DEFAULT PARTITION BY RANGE (id);
CREATE TABLE partition_index_review.leaf_table PARTITION OF partition_index_review.middle_table DEFAULT;
CREATE UNIQUE INDEX middle_preexisting ON ONLY partition_index_review.middle_table (id);
CREATE UNIQUE INDEX root_created ON partition_index_review.root_table (id);
CREATE UNIQUE INDEX leaf_explicit ON partition_index_review.leaf_table (id);

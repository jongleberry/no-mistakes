CREATE TABLE attachment_candidate (id int NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE attachment_leaf PARTITION OF attachment_candidate DEFAULT;
CREATE TABLE unrelated (id int);
ALTER TABLE IF EXISTS external_parent ATTACH PARTITION attachment_candidate DEFAULT;

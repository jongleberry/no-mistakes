CREATE TYPE metric AS (span int, count int);
CREATE TABLE arrays (id int, items int[], metrics metric[]) PARTITION BY RANGE (id);
CREATE TABLE arrays_leaf PARTITION OF arrays DEFAULT;
CREATE INDEX first_item ON arrays ((items[1]));
CREATE INDEX first_span ON arrays (((metrics[1]).span));

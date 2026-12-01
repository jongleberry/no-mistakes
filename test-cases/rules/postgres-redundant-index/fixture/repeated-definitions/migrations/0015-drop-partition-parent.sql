DROP TABLE review_parent;
CREATE TABLE review_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE review_child PARTITION OF review_parent FOR VALUES FROM (0) TO (10);
CREATE INDEX review_child_idx ON review_child (id);
CREATE TYPE review_kind AS ENUM ('old');
CREATE FUNCTION type_rename(review_kind) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;

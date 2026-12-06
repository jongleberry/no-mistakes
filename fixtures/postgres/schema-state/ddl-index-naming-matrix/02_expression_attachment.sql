CREATE TABLE expr_root (id int, payload text) PARTITION BY RANGE (id);
CREATE INDEX expr_parent_idx ON expr_root ((pg_catalog.lower(payload) || '')) WHERE id > 0;
CREATE TABLE expr_child (id int, payload text);
CREATE INDEX equivalent_child_idx ON expr_child ((((pg_catalog.lower(payload)) || ('') )))
    WHERE ((id) > (0));
ALTER TABLE expr_root ATTACH PARTITION expr_child DEFAULT;

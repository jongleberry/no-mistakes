CREATE TABLE disputed (id bigint NOT NULL);
CREATE INDEX disputed_idx ON disputed (id DESC);
CREATE TABLE inventory (id bigint NOT NULL);
CREATE INDEX inventory_present_idx ON inventory (id) WHERE id IS NOT NULL;

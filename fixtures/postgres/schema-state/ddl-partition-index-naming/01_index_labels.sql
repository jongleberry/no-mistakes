CREATE TABLE routes (id int, payload text, x int) PARTITION BY RANGE (id);
CREATE TABLE child PARTITION OF routes (
    CONSTRAINT child_x_idx CHECK (x >= 0),
    CONSTRAINT child_id_payload_key CHECK (id >= 0)
) DEFAULT;
CREATE INDEX ix_cast_column ON routes ((id::bigint));
CREATE INDEX ix_cast_type ON routes (((id + 1)::int));
CREATE INDEX ix_conditional ON routes ((CASE WHEN id > 0 THEN id ELSE 0 END));
CREATE INDEX ix_conditional_col ON routes ((CASE WHEN id > 0 THEN 0 ELSE id END));
CREATE INDEX ix_function ON routes (pg_catalog.LOWER(payload));
CREATE INDEX ix_arithmetic ON routes ((id + 2));
CREATE INDEX ix_array ON routes ((ARRAY[id]));
CREATE INDEX ix_plain ON routes (x);
ALTER TABLE routes ADD CONSTRAINT unique_route UNIQUE (id, payload);

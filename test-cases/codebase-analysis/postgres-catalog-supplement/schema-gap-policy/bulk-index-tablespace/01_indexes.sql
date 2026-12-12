CREATE TABLE retired_orders (id integer);
CREATE INDEX "all" ON retired_orders (id);
CREATE TABLE active_orders (id integer);
CREATE INDEX active_orders_id_idx ON active_orders (id);
ALTER INDEX ALL IN TABLESPACE pg_default SET TABLESPACE archive_indexes;
DROP TABLE retired_orders;

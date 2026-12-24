CREATE TABLE orders_archive (LIKE orders INCLUDING ALL);
CREATE TABLE orders_archive_old (LIKE orders_archive INCLUDING ALL);
CREATE TABLE orders_import (batch_id bigint NOT NULL, LIKE orders INCLUDING ALL);
CREATE TABLE urgent_orders (PRIMARY KEY (id)) INHERITS (orders);
CREATE TABLE events_new PARTITION OF events FOR VALUES FROM (100) TO (200);
ALTER TABLE events ATTACH PARTITION events_old FOR VALUES FROM (0) TO (100);
CREATE TABLE labels_archive (LIKE labels INCLUDING ALL);
CREATE TABLE urgent_labels (PRIMARY KEY (id), UNIQUE (slug)) INHERITS (labels);
-- LIKE copies the values of a generated column as a plain column by default.
CREATE TABLE labels_plain (LIKE labels, UNIQUE (slug));

CREATE TABLE prices_archive (LIKE prices INCLUDING ALL);
CREATE TABLE prices_archive_old (LIKE prices_archive INCLUDING ALL);
CREATE TABLE urgent_prices (PRIMARY KEY (id)) INHERITS (prices);
CREATE TABLE order_prices (PRIMARY KEY (id)) INHERITS (orders, prices);
CREATE TABLE metrics_new PARTITION OF metrics FOR VALUES FROM (100) TO (200);
ALTER TABLE metrics ATTACH PARTITION metrics_old FOR VALUES FROM (0) TO (100);
-- No migration creates vendor_orders, so this line is where the gap starts.
CREATE TABLE vendor_archive (LIKE vendor_orders INCLUDING ALL);

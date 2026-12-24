CREATE TABLE orders_archive (LIKE orders);
CREATE TABLE orders_archive_old (LIKE orders_archive);
CREATE TABLE urgent_orders () INHERITS (orders);
CREATE TABLE events_new PARTITION OF events FOR VALUES FROM (100) TO (200);
CREATE TABLE vip_orders (status feeling) INHERITS (orders);
CREATE TABLE labels_archive (LIKE labels);
-- Once the source is gone, only the saved catalog knows the type of the copy.
CREATE TABLE refunds_archive (LIKE refunds);
DROP TABLE refunds;

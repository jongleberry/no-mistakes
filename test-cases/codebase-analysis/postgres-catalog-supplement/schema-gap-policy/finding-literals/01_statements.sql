CREATE TABLE accounts (id bigint);
ALTER SUBSCRIPTION orders_sub CONNECTION 'host=db.internal password=sentinel-credential-leak';
CREATE TABLE t2 (note text DEFAULT 'sentinel-unterminated-literal;

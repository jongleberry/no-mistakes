SET search_path TO public;
CREATE TABLE tenant_orders (id int PRIMARY KEY, ref int, code int);
CREATE INDEX by_id ON tenant_orders (id);
CREATE INDEX by_ref_a ON tenant_orders (ref);
CREATE INDEX by_ref_b ON tenant_orders (ref);
CREATE INDEX by_code_a ON tenant_orders (code);
CREATE INDEX by_code_b ON tenant_orders (code);

SET search_path TO app;
CREATE TABLE tenant_orders (id int PRIMARY KEY, ref int, code int);
CREATE INDEX by_id ON tenant_orders (id);
CREATE INDEX by_ref_a ON tenant_orders (ref);
CREATE INDEX by_ref_b ON tenant_orders (ref);
CREATE INDEX by_code_a ON tenant_orders (code);
CREATE INDEX by_code_b ON tenant_orders (code);
DROP INDEX by_code_b;
CREATE TABLE carried (id bigint PRIMARY KEY, ref int);

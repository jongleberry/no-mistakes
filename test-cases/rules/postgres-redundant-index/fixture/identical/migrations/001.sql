CREATE TABLE orders (id bigint PRIMARY KEY, tenant_id bigint);
CREATE INDEX orders_tenant_1 ON orders (tenant_id);
CREATE INDEX orders_tenant_2 ON orders (tenant_id);
CREATE INDEX orders_id_plain ON orders (id);

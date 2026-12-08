CREATE TABLE deliveries (
    id integer PRIMARY KEY,
    tenant_id bigint NOT NULL,
    status text NOT NULL
);
CREATE INDEX deliveries_id_idx ON deliveries (id);

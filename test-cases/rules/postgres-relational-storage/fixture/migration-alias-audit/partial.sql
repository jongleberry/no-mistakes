CREATE TABLE dependent (
    aliased_id uuid,
    external_id text REFERENCES shared.orders
);

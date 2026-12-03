CREATE TABLE lookup (id int PRIMARY KEY);
CREATE TABLE routing (
    region int REFERENCES lookup,
    payload text,
    CONSTRAINT routing_unique UNIQUE (region, payload)
) PARTITION BY RANGE (region);
CREATE TABLE routing_leaf PARTITION OF routing DEFAULT;
CREATE TABLE receipts (
    region int,
    payload text,
    CONSTRAINT receipt_route FOREIGN KEY (region, payload)
        REFERENCES routing (region, payload)
);

CREATE TABLE ticket (old_id serial PRIMARY KEY);
CREATE SEQUENCE independent_sequence;
ALTER TABLE routing RENAME COLUMN region TO area;
ALTER TABLE ticket RENAME COLUMN old_id TO id;

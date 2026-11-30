BEGIN;
CREATE TABLE shipments (id bigint PRIMARY KEY);
SAVEPOINT before_index;
CREATE INDEX shipment_lookup ON shipments (id);
ROLLBACK TO SAVEPOINT before_index;
COMMIT;

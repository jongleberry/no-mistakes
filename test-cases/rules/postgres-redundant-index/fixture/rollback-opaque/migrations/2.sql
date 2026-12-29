BEGIN;
CALL migrate();
ROLLBACK;
CREATE TABLE gauges (slot int UNIQUE);
CREATE INDEX by_slot ON gauges (slot);

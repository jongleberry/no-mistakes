CREATE TABLE gauges (slot int UNIQUE, tag int UNIQUE);
CREATE INDEX by_slot ON gauges (slot);
CREATE INDEX by_tag ON gauges (tag);

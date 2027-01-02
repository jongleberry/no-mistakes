CREATE TABLE flags (paused boolean);
CREATE TABLE attached (paused boolean);
ALTER TABLE attached INHERIT flags;
ALTER TABLE attached NO INHERIT flags;
BEGIN;
ALTER TABLE attached INHERIT flags;
ROLLBACK;

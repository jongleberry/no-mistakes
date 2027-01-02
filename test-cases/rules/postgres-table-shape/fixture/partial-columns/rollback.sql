BEGIN;
CREATE TABLE t (LIKE base, paused boolean);
CREATE TABLE selected (LIKE base, visible boolean);
CREATE TABLE priced (LIKE base);
CREATE TABLE restricted_pending () INHERITS (base);
ROLLBACK;

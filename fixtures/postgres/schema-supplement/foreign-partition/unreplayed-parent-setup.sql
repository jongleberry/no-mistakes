CREATE SCHEMA archive_store;
CREATE TABLE archive_store.events (id integer) PARTITION BY RANGE (id);

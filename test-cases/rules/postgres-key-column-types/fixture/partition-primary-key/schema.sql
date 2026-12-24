CREATE TABLE menus (id bigint, served_on date, PRIMARY KEY (id, served_on)) PARTITION BY RANGE (served_on);
CREATE TABLE early_menus PARTITION OF menus FOR VALUES FROM ('2024-01-01') TO ('2025-01-01');
CREATE TABLE late_menus PARTITION OF menus FOR VALUES FROM ('2025-01-01') TO ('2026-01-01') PARTITION BY RANGE (served_on);
CREATE TABLE late_menus_a PARTITION OF late_menus FOR VALUES FROM ('2025-01-01') TO ('2025-07-01');
CREATE TABLE attached_menus (id bigint NOT NULL, served_on date NOT NULL);
ALTER TABLE menus ATTACH PARTITION attached_menus FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');

CREATE TABLE logs (id bigint, logged_on date) PARTITION BY RANGE (logged_on);
CREATE TABLE logs_a PARTITION OF logs (PRIMARY KEY (id)) DEFAULT;

CREATE SCHEMA archive;
CREATE TABLE archive.receipts (id bigint PRIMARY KEY) PARTITION BY HASH (id);
CREATE TABLE receipts_0 PARTITION OF archive.receipts FOR VALUES WITH (MODULUS 1, REMAINDER 0);

CREATE TABLE plates (id bigint PRIMARY KEY);
CREATE TABLE soup_plates (PRIMARY KEY (id)) INHERITS (plates);

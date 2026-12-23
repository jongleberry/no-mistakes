CREATE SCHEMA legacy;
CREATE TABLE items (id bigint PRIMARY KEY, note text);
CREATE TABLE measurements (id bigint, note text) PARTITION BY RANGE (id);

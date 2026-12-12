CREATE SCHEMA audit;
CREATE TYPE audit.mood AS ENUM ('fine');
CREATE TABLE t (id bigint, how audit.mood, LIKE missing_source INCLUDING ALL);

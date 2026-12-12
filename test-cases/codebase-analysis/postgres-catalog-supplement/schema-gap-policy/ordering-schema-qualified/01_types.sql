CREATE TYPE mood AS ENUM ('fine');
CREATE TABLE t (id bigint, how mood, LIKE missing_source INCLUDING ALL);

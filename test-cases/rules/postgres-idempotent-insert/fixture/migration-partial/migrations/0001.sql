CREATE TABLE plain (id int PRIMARY KEY, note text);
CREATE TABLE opaque (id int PRIMARY KEY, note text);
ALTER TABLE opaque ALTER COLUMN note SET EXPRESSION AS (id::text);

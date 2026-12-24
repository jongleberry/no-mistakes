-- An unread statement on the parent still reaches a table created from it, not a copy.
CREATE TABLE late (id bigint PRIMARY KEY, title text, note text);
CREATE TABLE late_copy (LIKE late INCLUDING ALL);
CREATE TABLE late_child (PRIMARY KEY (id)) INHERITS (late);
ALTER TABLE late ALTER COLUMN note SET EXPRESSION AS (upper(title));

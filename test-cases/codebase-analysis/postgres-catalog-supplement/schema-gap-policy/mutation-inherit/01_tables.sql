CREATE TABLE parent (id bigint, tags text[]);
CREATE TABLE child (extra int) INHERITS (parent);
PREPARE stmt AS 'ALTER TABLE parent ALTER COLUMN tags TYPE text USING tags[1]';
EXECUTE stmt;

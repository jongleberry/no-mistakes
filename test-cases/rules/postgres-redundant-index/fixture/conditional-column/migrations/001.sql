CREATE TABLE things (existing bigint);
ALTER TABLE things ADD COLUMN IF NOT EXISTS existing bigint UNIQUE;
CREATE INDEX existing_plain ON things (existing);
ALTER TABLE things ADD COLUMN IF NOT EXISTS code bigint UNIQUE;
CREATE INDEX code_plain ON things (code);
ALTER TABLE things ADD COLUMN IF NOT EXISTS id bigint PRIMARY KEY;
CREATE INDEX id_plain ON things (id);

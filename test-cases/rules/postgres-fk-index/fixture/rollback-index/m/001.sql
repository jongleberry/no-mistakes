-- migrate:up
CREATE TABLE p (id BIGINT PRIMARY KEY);
CREATE TABLE c (id BIGINT PRIMARY KEY, p_id BIGINT REFERENCES p (id));
-- migrate:down
CREATE INDEX c_parent ON c (p_id);

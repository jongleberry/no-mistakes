-- +goose Up
CREATE TABLE jobs (id bigint PRIMARY KEY);
-- +goose Down
ALTER TABLE jobs ADD COLUMN;
INSERT INTO jobs (id) VALUES (;

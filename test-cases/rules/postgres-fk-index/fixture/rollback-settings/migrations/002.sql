-- +goose Up
CREATE INDEX IF NOT EXISTS jobs_state ON jobs (state);
-- +goose Down
SET search_path TO public;
DROP INDEX jobs_state;

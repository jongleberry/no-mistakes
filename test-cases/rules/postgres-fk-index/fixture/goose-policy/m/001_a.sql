-- +goose Up
INSERT INTO countries (code) VALUES ('US');
-- +goose Down
TRUNCATE countries;
SELECT pg_sleep(1);

-- +goose Up
ALTER TABLE notes ADD COLUMN user_id uuid REFERENCES users (id);
-- +goose Down
ALTER TABLE notes DROP COLUMN user_id;

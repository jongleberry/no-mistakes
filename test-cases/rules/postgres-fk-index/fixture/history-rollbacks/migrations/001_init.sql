-- migrate:up
CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE orders (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX orders_user_id_idx ON orders (user_id);
CREATE TABLE invoices (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE TABLE notes (id uuid PRIMARY KEY, title text);
-- migrate:down
DROP INDEX orders_user_id_idx;
DROP TABLE invoices;

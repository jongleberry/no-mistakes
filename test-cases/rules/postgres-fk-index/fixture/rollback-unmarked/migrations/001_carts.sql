CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE carts (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX carts_user_id_idx ON carts (user_id);

CREATE TABLE reviews (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX reviews_user_id_idx ON reviews (user_id);

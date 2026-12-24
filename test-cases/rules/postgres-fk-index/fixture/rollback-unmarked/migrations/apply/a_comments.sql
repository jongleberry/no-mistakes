CREATE TABLE comments (id uuid PRIMARY KEY, user_id uuid);
CREATE TABLE votes (id uuid PRIMARY KEY);
CREATE TABLE pins (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX pins_user_id_idx ON pins (user_id);

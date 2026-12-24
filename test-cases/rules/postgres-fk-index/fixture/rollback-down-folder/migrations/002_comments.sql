CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid);
CREATE TABLE votes (id uuid PRIMARY KEY);
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE TABLE marks (id uuid PRIMARY KEY, state text, post_id uuid REFERENCES posts (id));
CREATE INDEX marks_post_id_state_idx ON marks (post_id, state);
CREATE TABLE pins (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX pins_post_id_idx ON pins (post_id);
CREATE TABLE shares (id uuid PRIMARY KEY, article_id uuid REFERENCES posts (id));

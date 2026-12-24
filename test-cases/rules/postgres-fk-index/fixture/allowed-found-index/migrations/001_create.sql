CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE TABLE events (id uuid NOT NULL, owner_id uuid NOT NULL, PRIMARY KEY (owner_id, id)) PARTITION BY HASH (owner_id);
CREATE TABLE events_0 PARTITION OF events (FOREIGN KEY (owner_id) REFERENCES posts (id)) FOR VALUES WITH (MODULUS 1, REMAINDER 0);

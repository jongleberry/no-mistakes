CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, body text);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid, score integer);
CREATE TABLE drafts (id uuid PRIMARY KEY, title text);

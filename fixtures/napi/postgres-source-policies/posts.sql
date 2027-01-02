CREATE TABLE posts (id bigint PRIMARY KEY, paused boolean);
ALTER TABLE posts ADD COLUMN resumed_on timestamp;
SELECT p.id FROM posts p JOIN eligibility e ON p.id = e.post_id;
SELECT p.id FROM posts p;

-- Neither key has an index, and only rollbacks of earlier migrations remove them.
ALTER TABLE comments ADD FOREIGN KEY (post_id) REFERENCES posts (id);
ALTER TABLE votes ADD FOREIGN KEY (post_id) REFERENCES posts (id);
CREATE INDEX reads_post_seen_idx ON reads (post_id, seen_at);

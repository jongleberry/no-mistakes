ALTER TABLE comments ADD FOREIGN KEY (post_id) REFERENCES posts (id);

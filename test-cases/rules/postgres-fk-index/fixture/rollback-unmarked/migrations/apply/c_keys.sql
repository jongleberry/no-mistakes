ALTER TABLE comments ADD FOREIGN KEY (user_id) REFERENCES users (id);
ALTER TABLE votes ADD FOREIGN KEY (user_id) REFERENCES users (id);

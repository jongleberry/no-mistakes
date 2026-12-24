-- The role that runs the migrations has the search path app, public.
ALTER TABLE comments ADD FOREIGN KEY (post_id) REFERENCES posts (id);

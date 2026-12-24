CREATE SCHEMA app;
CREATE TABLE app.posts (id uuid PRIMARY KEY);
CREATE TABLE app.comments (id uuid PRIMARY KEY, post_id uuid);

CREATE TABLE projects (
  owner_user_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE projects ADD CONSTRAINT fk FOREIGN KEY (owner_user_id) REFERENCES users (id);

CREATE TABLE tasks (
  assignee_user_id uuid
);

CREATE TABLE teams (
  id uuid
);

ALTER TABLE teams ADD UNIQUE (id);
ALTER TABLE tasks ADD CONSTRAINT fk FOREIGN KEY (assignee_user_id) REFERENCES teams (id);

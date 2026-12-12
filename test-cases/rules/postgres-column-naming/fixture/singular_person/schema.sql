CREATE TABLE friends (
  friend_id uuid
);

CREATE TABLE people (
  id uuid
);

ALTER TABLE people ADD UNIQUE (id);
ALTER TABLE friends ADD CONSTRAINT fk FOREIGN KEY (friend_id) REFERENCES people (id);

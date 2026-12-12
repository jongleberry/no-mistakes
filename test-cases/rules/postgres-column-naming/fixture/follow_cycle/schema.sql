CREATE TABLE a (
  k uuid,
  user_id uuid
);

CREATE TABLE b (
  k uuid,
  user_id uuid
);

ALTER TABLE b ADD UNIQUE (k, user_id);
ALTER TABLE a ADD UNIQUE (k, user_id);
ALTER TABLE a ADD CONSTRAINT fk FOREIGN KEY (k, user_id) REFERENCES b (k, user_id);
ALTER TABLE b ADD CONSTRAINT fk FOREIGN KEY (k, user_id) REFERENCES a (k, user_id);

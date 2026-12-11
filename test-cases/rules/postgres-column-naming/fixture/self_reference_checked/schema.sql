CREATE TABLE categories (
  parent_id uuid,
  id uuid,
  PRIMARY KEY (id)
);

ALTER TABLE categories ADD CONSTRAINT fk FOREIGN KEY (parent_id) REFERENCES categories (id);

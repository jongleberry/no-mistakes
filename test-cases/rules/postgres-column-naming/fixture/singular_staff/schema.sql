CREATE TABLE members (
  member_id uuid
);

CREATE TABLE staff (
  id uuid
);

ALTER TABLE staff ADD UNIQUE (id);
ALTER TABLE members ADD CONSTRAINT fk FOREIGN KEY (member_id) REFERENCES staff (id);

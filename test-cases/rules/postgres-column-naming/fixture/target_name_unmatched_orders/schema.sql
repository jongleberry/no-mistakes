CREATE TABLE notes (
  note_id uuid
);

CREATE TABLE orders (
  id uuid
);

ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE notes ADD CONSTRAINT fk FOREIGN KEY (note_id) REFERENCES orders (id);

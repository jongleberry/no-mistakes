CREATE TABLE notes (
  note_id uuid
);

CREATE TABLE t_order (
  id uuid
);

ALTER TABLE t_order ADD UNIQUE (id);
ALTER TABLE notes ADD CONSTRAINT fk FOREIGN KEY (note_id) REFERENCES t_order (id);

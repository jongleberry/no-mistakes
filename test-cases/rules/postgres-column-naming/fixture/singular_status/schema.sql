CREATE TABLE rows (
  row_id uuid
);

CREATE TABLE statuses (
  id uuid
);

ALTER TABLE statuses ADD UNIQUE (id);
ALTER TABLE rows ADD CONSTRAINT fk FOREIGN KEY (row_id) REFERENCES statuses (id);

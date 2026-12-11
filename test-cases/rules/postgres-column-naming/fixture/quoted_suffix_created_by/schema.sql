CREATE TABLE lines (
  created_by_id uuid
);

CREATE TABLE "Users" (
  id uuid
);

ALTER TABLE "Users" ADD UNIQUE (id);
ALTER TABLE lines ADD CONSTRAINT fk FOREIGN KEY (created_by_id) REFERENCES "Users" (id);

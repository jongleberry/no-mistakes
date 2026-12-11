CREATE TABLE lines (
  user_id uuid
);

CREATE TABLE "users" (
  id uuid
);

ALTER TABLE "users" ADD UNIQUE (id);
ALTER TABLE lines ADD CONSTRAINT fk FOREIGN KEY (user_id) REFERENCES "users" (id);

CREATE TABLE lines (
  user_id uuid
);

CREATE TABLE "Users" (
  id uuid
);

ALTER TABLE "Users" ADD UNIQUE (id);
ALTER TABLE lines ADD CONSTRAINT fk FOREIGN KEY (user_id) REFERENCES "Users" (id);

CREATE TABLE parent (id bigint PRIMARY KEY);
CREATE TABLE child (a_id bigint, real_id bigint REFERENCES parent(id));
ALTER TABLE child ADD COLUMN IF NOT EXISTS a_id bigint UNIQUE REFERENCES parent(id);
ALTER TABLE child ADD COLUMN IF NOT EXISTS real_id bigint PRIMARY KEY DEFAULT 1 CHECK (real_id > 0) REFERENCES parent(id);
ALTER TABLE child ADD COLUMN IF NOT EXISTS a_id bigint REFERENCES parent(id),
  ADD CONSTRAINT actual FOREIGN KEY (a_id) REFERENCES parent(id);
ALTER TABLE child ADD COLUMN IF NOT EXISTS real_id bigint REFERENCES parent(id),
  ADD COLUMN IF NOT EXISTS new_id bigint REFERENCES parent(id);

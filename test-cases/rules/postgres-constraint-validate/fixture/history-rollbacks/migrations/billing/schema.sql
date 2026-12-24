CREATE TABLE payments (id uuid PRIMARY KEY, total integer);
ALTER TABLE payments ADD CONSTRAINT payments_total_check CHECK (total > 0) NOT VALID;

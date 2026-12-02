UPDATE ledger SET derived = 3 WHERE id = 1;
ALTER TABLE audit.ledger ADD COLUMN derived integer;
CREATE TABLE audit.entries (id integer, derived integer);
UPDATE ledger SET derived = 4 WHERE id = 1;
UPDATE entries SET derived = 5 WHERE id = 1;
UPDATE audit.ledger SET derived = 6 WHERE id = 1;

-- Unbounded: non-ONLY scans on an ordinary inheritance parent (accounts has INHERITS child legacy_accounts).
SELECT id FROM accounts WHERE id = $1;
SELECT id FROM accounts WHERE email = $1;
SELECT id FROM accounts WHERE ctid = $1;
UPDATE accounts SET email = $2 WHERE id = $1;
DELETE FROM accounts WHERE id = $1;

-- Bounded: ONLY scans on the inheritance parent enforce the parent's own unique keys and ctid.
SELECT id FROM ONLY accounts WHERE id = $1;
SELECT id FROM ONLY accounts WHERE email = $1;
SELECT id FROM ONLY accounts WHERE ctid = $1;
UPDATE ONLY accounts SET email = $2 WHERE id = $1;
DELETE FROM ONLY accounts WHERE id = $1;

-- Bounded: explicit LIMIT on inheritance parent, leaf child table, partitioned parent, and ordinary table.
SELECT id FROM accounts WHERE id = $1 LIMIT 1;
SELECT id FROM legacy_accounts WHERE id = $1;
SELECT id FROM events WHERE id = $1;
SELECT id FROM profiles WHERE id = $1;

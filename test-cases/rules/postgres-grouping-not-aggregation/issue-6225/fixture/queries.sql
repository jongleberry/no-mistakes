-- Non-ONLY scans on an ordinary inheritance parent: parent keys do not prove uniqueness across children.
SELECT DISTINCT id FROM accounts;
SELECT id, email FROM accounts GROUP BY id, email;

-- ONLY scans on the inheritance parent: parent keys prove uniqueness within the parent table.
SELECT DISTINCT id FROM ONLY accounts;
SELECT id, email FROM ONLY accounts GROUP BY id, email;

-- Controls: leaf child, partitioned parent, and ordinary table retain unique-key proofs.
SELECT DISTINCT id FROM legacy_accounts;
SELECT DISTINCT id FROM events;
SELECT DISTINCT id FROM profiles;

SELECT * FROM accounts WHERE email = $1;
SELECT id FROM accounts WHERE CAST(id AS text) = $1 LIMIT 1;
SELECT DISTINCT id FROM accounts WHERE id = $1;
SELECT s.display_name FROM accounts AS a JOIN account_summary AS s ON s.id = a.id LIMIT 1;
SELECT payload FROM events WHERE account_id = $1 LIMIT 1;
SELECT id FROM accounts WHERE email = $1 OR id IS NULL LIMIT 1;
SELECT id FROM accounts WHERE lower(id::text) = $1 LIMIT 1;
SELECT id FROM accounts;

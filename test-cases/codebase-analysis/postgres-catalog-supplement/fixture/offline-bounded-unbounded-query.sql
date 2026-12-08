SELECT id, email FROM accounts WHERE email = $1;
SELECT id FROM deferred_accounts WHERE id = $1;

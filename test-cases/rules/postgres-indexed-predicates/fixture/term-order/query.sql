SELECT * FROM tickets WHERE owner_id = 1 AND status = $1;
SELECT * FROM orders WHERE owner_id = 1 AND status = $1;
SELECT * FROM tickets WHERE owner_id = 1 AND status = 'open' AND deleted_at IS NULL;
SELECT * FROM orders WHERE owner_id = 1 AND status = 'open' AND deleted_at IS NULL;
SELECT * FROM tickets WHERE owner_id = 1 AND status = $1 AND deleted_at IS NULL;
SELECT * FROM orders WHERE owner_id = 1 AND status = $1 AND deleted_at IS NULL;

CREATE TABLE tickets (owner_id int, status text, deleted_at timestamp);
CREATE TABLE orders (owner_id int, status text, deleted_at timestamp);
CREATE INDEX tickets_active ON tickets(owner_id) WHERE status = 'open' AND deleted_at IS NULL;
CREATE INDEX orders_active ON orders(owner_id) WHERE deleted_at IS NULL AND status = 'open';

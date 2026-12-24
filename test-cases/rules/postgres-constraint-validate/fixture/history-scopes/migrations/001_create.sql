CREATE SCHEMA shop;
CREATE SCHEMA archive;
CREATE TABLE shop.items (id uuid PRIMARY KEY, body text);
CREATE TABLE archive.items (id uuid PRIMARY KEY, body text);
CREATE TABLE orders (id uuid PRIMARY KEY, item_id uuid, total integer, state text);
ALTER TABLE shop.items ADD CONSTRAINT items_body_check CHECK (body <> '') NOT VALID;
ALTER TABLE archive.items ADD CONSTRAINT items_body_check CHECK (body <> '') NOT VALID;
ALTER TABLE orders ADD CONSTRAINT orders_total_check CHECK (total > 0) NOT VALID, ADD CONSTRAINT orders_state_check CHECK (state <> '') NOT VALID;
ALTER TABLE orders ADD CONSTRAINT orders_item_fkey FOREIGN KEY (item_id) REFERENCES shop.items (id) NOT VALID;

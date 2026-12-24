-- Only one of the two tables of this name still has the constraint.
ALTER TABLE archive.items DROP CONSTRAINT items_body_check;
-- One of the two constraints that a single statement added is gone.
ALTER TABLE orders DROP CONSTRAINT orders_total_check;
ALTER TABLE orders VALIDATE CONSTRAINT orders_item_fkey;

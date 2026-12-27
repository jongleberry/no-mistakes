CREATE INDEX orders_a ON public.orders (id);
CREATE INDEX orders_b ON public.orders (id);
CREATE INDEX items_a ON items (id);
CREATE INDEX items_b ON items (id);
ALTER TABLE items ADD UNIQUE (code);
CREATE INDEX items_code ON items (code);

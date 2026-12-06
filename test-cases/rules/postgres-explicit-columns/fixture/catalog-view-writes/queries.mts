import { query } from "@example/db";

query("SELECT p.* FROM (SELECT 1 AS id) m JOIN visible_items p ON p.id = m.id");
query("SELECT c.* FROM pg_catalog.pg_class c JOIN pg_inherits i ON i.inhrelid = c.oid");
query("SELECT i.* FROM pg_catalog.pg_inherits i");
query("SELECT c.* FROM other.pg_class c");

export function seedItems() {
  query("INSERT INTO items (id, quantity) VALUES (1, 5), (2, 8)");
  query("INSERT INTO public.items VALUES (1, 5), (2, 8)");
  query("UPDATE public.items SET quantity = 5 WHERE id = 1");
  query("INSERT INTO public.items VALUES (1, 5, 10), (2, 8, 16)");
  query("UPDATE items SET doubled = 10 WHERE id = 1");
  query("INSERT INTO other.items (id, quantity) VALUES (1, 5), (2, 8)");
  query("EXPLAIN ANALYZE UPDATE items SET doubled = 10 WHERE id = 1");
  query("INSERT INTO public.future_items (id, generated_note) VALUES (1, 2), (2, 3)");
  query("UPDATE public.conditional_items SET stored_note = 1 WHERE id = 1");
}

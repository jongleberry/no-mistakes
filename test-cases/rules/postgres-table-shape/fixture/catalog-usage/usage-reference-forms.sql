EXPLAIN SELECT item FROM planned_items;
PREPARE item_lookup AS SELECT id FROM prepared_items;
DECLARE item_cursor CURSOR FOR SELECT payload FROM cursor_items;
INSERT INTO positional_items VALUES (1, 'note');
SELECT 1 FROM public.independent_items();
SELECT 1 FROM public.function_with_subquery((SELECT ref FROM actual_items));

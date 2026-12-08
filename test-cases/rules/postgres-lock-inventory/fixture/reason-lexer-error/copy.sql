COPY items (note) FROM stdin;
it's fine
-- deadlock-safe: data row is not a comment
\.
-- deadlock-safe: real comment after COPY data
SELECT id FROM items FOR UPDATE;

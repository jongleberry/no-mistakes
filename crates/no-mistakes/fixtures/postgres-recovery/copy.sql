COPY t (a) FROM stdin;
1;2
\.
SELECT a FROM t WHERE b =;
DELETE FROM next_one;
COPY FROM stdin;
1
\.
DELETE FROM last_one;

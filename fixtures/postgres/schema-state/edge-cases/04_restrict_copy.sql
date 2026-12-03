\restrict testkey123
COPY public.imported (id, label) FROM stdin;
1	hello; world
2	-- not a comment;
\.
\unrestrict testkey123
CREATE TABLE public.after_copy (id integer PRIMARY KEY);

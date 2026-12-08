CREATE TABLE public.events (
  id integer NOT NULL,
  bucket integer NOT NULL,
  payload text
) PARTITION BY LIST (bucket);

CREATE TABLE public.events_p1 PARTITION OF public.events FOR VALUES IN (1) PARTITION BY RANGE (id);
CREATE TABLE public.events_p1_a PARTITION OF public.events_p1 FOR VALUES FROM (0) TO (100);
CREATE TABLE public.events_p2 PARTITION OF public.events FOR VALUES IN (2);
CREATE TABLE public.events_inherited () INHERITS (public.events_p2);

CREATE INDEX events_payload_idx ON public.events (payload);
ALTER INDEX public.events_payload_idx RENAME TO events_payload_renamed_idx;

CREATE TABLE public.users (id serial PRIMARY KEY, email text UNIQUE);
CREATE TABLE public.users_copy (id serial PRIMARY KEY, email text UNIQUE);
ALTER TABLE public.users DROP CONSTRAINT users_email_key;
CREATE INDEX users_email_key ON public.users (email);

DROP TABLE public.events_p2;

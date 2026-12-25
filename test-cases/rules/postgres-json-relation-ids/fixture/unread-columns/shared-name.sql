CREATE TABLE public.entries (id bigint PRIMARY KEY, title text NOT NULL);
CREATE TABLE audit.entries (id bigint PRIMARY KEY, payload jsonb NOT NULL);

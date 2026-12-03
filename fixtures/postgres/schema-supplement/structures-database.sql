CREATE TABLE public.parent (id bigint PRIMARY KEY);
CREATE TABLE public.entries (
    id bigint NOT NULL,
    parent_id bigint,
    email text,
    CONSTRAINT entries_other_fk FOREIGN KEY (parent_id) REFERENCES public.parent (id),
    CONSTRAINT entries_parent_key UNIQUE (parent_id),
    CONSTRAINT entries_same_fk FOREIGN KEY (id) REFERENCES public.parent (id),
    CONSTRAINT entries_same_key UNIQUE (id),
    CONSTRAINT entries_check CHECK (id > 1)
);
CREATE INDEX entries_email_expr_idx ON public.entries (lower(email));
CREATE INDEX entries_id_idx ON public.entries (id);
CREATE INDEX entries_field_idx ON public.entries (parent_id);
CREATE TABLE public.events (id bigint, bucket integer) PARTITION BY RANGE (id);

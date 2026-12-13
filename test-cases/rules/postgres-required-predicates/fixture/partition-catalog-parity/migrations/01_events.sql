CREATE TABLE public.events (
    id uuid NOT NULL,
    owner_id uuid NOT NULL,
    parent_id uuid NOT NULL
) PARTITION BY RANGE (id);
CREATE TABLE public.events_first PARTITION OF public.events
    FOR VALUES FROM (MINVALUE) TO ('80000000-0000-0000-0000-000000000000');
CREATE TABLE public.events_last PARTITION OF public.events
    FOR VALUES FROM ('80000000-0000-0000-0000-000000000000') TO (MAXVALUE);

CREATE TABLE public.indexed_events (id uuid NOT NULL, owner_id uuid NOT NULL)
    PARTITION BY RANGE (id);
CREATE TABLE public.indexed_events_first PARTITION OF public.indexed_events
    FOR VALUES FROM (MINVALUE) TO ('80000000-0000-0000-0000-000000000000');
CREATE TABLE public.indexed_events_last PARTITION OF public.indexed_events
    FOR VALUES FROM ('80000000-0000-0000-0000-000000000000') TO (MAXVALUE);
CREATE INDEX indexed_events_owner_id_idx ON public.indexed_events (owner_id, id);

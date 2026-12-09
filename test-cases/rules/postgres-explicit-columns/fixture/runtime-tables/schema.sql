CREATE TABLE public.events (
    event_id bigint NOT NULL,
    happened_at timestamptz NOT NULL,
    payload jsonb NOT NULL
) PARTITION BY RANGE (happened_at);

CREATE TABLE public.events_202501 (event_id bigint NOT NULL);
CREATE TABLE public.inbox_template (message_id bigint NOT NULL);
CREATE VIEW public.events_202502 AS SELECT event_id FROM public.events;

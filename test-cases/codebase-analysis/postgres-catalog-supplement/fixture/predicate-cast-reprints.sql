CREATE SCHEMA archive;
CREATE TYPE public.invoice_state AS ENUM ('paid', 'open');
CREATE TYPE archive.invoice_state AS ENUM ('paid', 'open');
CREATE TABLE predicate_events (
    id bigint NOT NULL,
    state public.invoice_state,
    event_time timestamp(3) NOT NULL,
    event_date date NOT NULL
);
CREATE INDEX recent_events_idx ON predicate_events (id)
    WHERE event_time >= '2026-01-01 00:00:00.001';
CREATE INDEX open_events_idx ON predicate_events (id)
    WHERE state IS DISTINCT FROM 'paid';
CREATE MATERIALIZED VIEW events_by_date AS SELECT id, event_date FROM predicate_events;
CREATE INDEX recent_materialized_events_idx ON events_by_date (id)
    WHERE event_date >= '2026-01-01';

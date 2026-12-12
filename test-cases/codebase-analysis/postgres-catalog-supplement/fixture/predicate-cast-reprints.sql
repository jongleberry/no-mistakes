CREATE SCHEMA archive;
CREATE TYPE public.invoice_state AS ENUM ('paid', 'open');
CREATE TYPE archive.invoice_state AS ENUM ('paid', 'open');
CREATE TABLE predicate_events (
    id bigint NOT NULL,
    state public.invoice_state,
    event_time timestamp(3) NOT NULL,
    event_date date NOT NULL,
    status varchar(20),
    currency char(3),
    amount numeric(10,2)
);
CREATE INDEX recent_events_idx ON predicate_events (id)
    WHERE event_time >= '2026-01-01 00:00:00.001';
CREATE INDEX open_events_idx ON predicate_events (id)
    WHERE state IS DISTINCT FROM 'paid';
CREATE MATERIALIZED VIEW events_by_date AS SELECT id, event_date FROM predicate_events;
CREATE INDEX recent_materialized_events_idx ON events_by_date (id)
    WHERE event_date >= '2026-01-01';
CREATE INDEX paid_events_idx ON predicate_events (id)
    WHERE state IS NOT DISTINCT FROM 'paid';
CREATE INDEX paid_status_idx ON predicate_events (id)
    WHERE status = 'paid';
CREATE INDEX usd_events_idx ON predicate_events (id)
    WHERE currency = 'USD';
CREATE INDEX positive_events_idx ON predicate_events (id)
    WHERE amount > '0';

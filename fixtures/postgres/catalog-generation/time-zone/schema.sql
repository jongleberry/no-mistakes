CREATE SCHEMA time_zone_demo;

CREATE TABLE time_zone_demo.events (occurred_at timestamptz);

CREATE INDEX events_occurred_at_idx ON time_zone_demo.events
  (COALESCE(occurred_at, TIMESTAMPTZ '2026-01-01 00:00:00+00'));

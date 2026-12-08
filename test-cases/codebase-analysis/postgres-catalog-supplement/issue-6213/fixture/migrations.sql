CREATE SCHEMA audit;
CREATE TABLE audit.events (
  id bigint,
  created_at timestamptz
) PARTITION BY RANGE (created_at);
CREATE TABLE public.events (
  id bigint,
  created_at timestamptz
) PARTITION BY RANGE (created_at);
CREATE TABLE public.events_2025 PARTITION OF audit.events
  FOR VALUES FROM ('2025-01-01') TO ('2026-01-01');

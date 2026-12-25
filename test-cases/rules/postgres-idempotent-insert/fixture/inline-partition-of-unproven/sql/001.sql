CREATE TABLE events_2026 PARTITION OF events
  FOR VALUES FROM (1) TO (100);

INSERT INTO events_2026 (id, raw_code)
VALUES (1, 10)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;

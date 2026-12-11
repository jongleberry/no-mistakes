CREATE TABLE events (id integer PRIMARY KEY, account_id text NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;

DO $$
BEGIN
  EXECUTE 'CREATE TABLE events_first (id integer)';
  RAISE check_violation;
EXCEPTION WHEN check_violation THEN
  NULL;
END;
$$;

CREATE TABLE IF NOT EXISTS events_first PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100);

CREATE TABLE control_events (id integer PRIMARY KEY, account_id text NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE control_events_default PARTITION OF control_events DEFAULT;
CREATE TABLE control_events_first (id integer);
CREATE TABLE IF NOT EXISTS control_events_first PARTITION OF control_events
  FOR VALUES FROM (MINVALUE) TO (100);

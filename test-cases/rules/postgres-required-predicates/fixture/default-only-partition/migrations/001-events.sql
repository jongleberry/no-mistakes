CREATE TABLE events (id uuid PRIMARY KEY, account_id uuid NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;

CREATE TABLE ranged_events (id uuid PRIMARY KEY, account_id uuid NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE ranged_events_first PARTITION OF ranged_events
  FOR VALUES FROM (MINVALUE) TO ('80000000-0000-0000-0000-000000000000');
CREATE TABLE ranged_events_default PARTITION OF ranged_events DEFAULT;

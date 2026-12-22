CREATE TABLE analytics_events (
  id uuid PRIMARY KEY DEFAULT uuidv7(),
  created_at timestamptz DEFAULT now(),
  amount_minor_units bigint,
  entity_type text,
  entity_id uuid
);

CREATE TABLE topics (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid()
);

CREATE TABLE feeds (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid()
);

CREATE TABLE audit_orders (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  actor_id uuid,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  payload jsonb,
  CHECK (num_nonnulls(topic_id, feed_id) = 1)
);

CREATE TABLE audit_invoices (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  actor_id uuid,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  payload json,
  CHECK (num_nonnulls(topic_id, feed_id) = 1)
);

CREATE TABLE jobs (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  lease_token uuid
);

CREATE TABLE locks (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  lease_token uuid
);

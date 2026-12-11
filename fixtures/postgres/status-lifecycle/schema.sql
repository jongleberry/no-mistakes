CREATE TYPE payment_statuses AS ENUM ('queued');
CREATE TYPE invoice_statuses AS ENUM ('queued');
CREATE TYPE timestamp_status AS ENUM ('queued');
CREATE TYPE timestamptz_flag AS ENUM ('queued');

CREATE TABLE deliveries (
  id uuid NOT NULL,
  state text NOT NULL,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);

CREATE TABLE payments (
  id uuid NOT NULL,
  status payment_statuses NOT NULL,
  payment_failed_at timestamp,
  paid_at timestamptz
);

CREATE TABLE invoices (
  id uuid NOT NULL,
  status invoice_statuses NOT NULL GENERATED ALWAYS AS (NULL) STORED,
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);

CREATE TABLE invoice_drafts (
  id uuid NOT NULL,
  status text NOT NULL,
  sent_at timestamp with time zone
);

CREATE TABLE receipts (
  id uuid NOT NULL,
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);

CREATE TABLE orders (
  id uuid NOT NULL,
  status text NOT NULL,
  created_at timestamp with time zone NOT NULL,
  updated_at timestamp with time zone NOT NULL
);

CREATE TABLE dated_approvals (
  id uuid NOT NULL,
  status text NOT NULL,
  approved_at date,
  started_at timestamp with time zone
);

CREATE TABLE both_names (
  state text NOT NULL,
  status text NOT NULL,
  started_at timestamp with time zone,
  finished_at timestamp with time zone
);

CREATE TABLE generated_state (
  status text NOT NULL GENERATED ALWAYS AS (NULL) STORED,
  state text NOT NULL,
  sent_at timestamp with time zone,
  bounced_at timestamp with time zone
);

CREATE TABLE preview_invoices (
  status text GENERATED ALWAYS AS (NULL) STORED,
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);

CREATE TABLE resent_jobs (
  status text NOT NULL,
  resent_at timestamp with time zone,
  failed_at timestamp with time zone
);

CREATE TABLE payment_intents (
  status text NOT NULL,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);

CREATE TABLE projected_events (
  status text NOT NULL,
  sent_at timestamp with time zone GENERATED ALWAYS AS (NULL) STORED,
  failed_at timestamptz GENERATED ALWAYS AS (NULL) STORED
);

CREATE TABLE event_lists (
  status text NOT NULL,
  sent_at timestamp[],
  failed_at timestamptz[]
);

CREATE TABLE status_history (
  status text[] NOT NULL,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);

CREATE TABLE precise_events (
  status text NOT NULL,
  sent_at timestamp(6) with time zone,
  failed_at timestamptz(6)
);

CREATE TABLE named_types (
  status text NOT NULL,
  sent_at timestamp_status,
  failed_at timestamptz_flag
);

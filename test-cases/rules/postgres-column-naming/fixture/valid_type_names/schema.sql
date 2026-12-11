CREATE TABLE invoices (
  due_at timestamp with time zone,
  issued_on date
);

CREATE TABLE accounts (
  is_active boolean
);

CREATE TABLE votes (
  score_is_neutral boolean
);

CREATE TABLE daily_totals (
  day date
);

CREATE TABLE sync_jobs (
  cursor_order_id uuid
);

CREATE TABLE flags (
  active boolean[]
);

CREATE TABLE ids (
  thing_id uuid[]
);

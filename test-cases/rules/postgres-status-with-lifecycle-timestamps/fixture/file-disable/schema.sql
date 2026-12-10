-- no-mistakes-disable-file postgres-status-with-lifecycle-timestamps

CREATE TABLE deliveries (
  state text NOT NULL,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);

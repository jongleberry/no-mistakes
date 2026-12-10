CREATE TABLE deliveries ( -- no-mistakes-disable-line postgres-status-with-lifecycle-timestamps
  state text NOT NULL,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);

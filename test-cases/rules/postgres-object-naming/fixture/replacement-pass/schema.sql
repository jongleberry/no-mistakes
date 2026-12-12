CREATE TYPE amazon_ses_status AS ENUM ('ok');

CREATE TABLE amazon_ses_bounce_events (
  amazon_ses_id text
);

CREATE TABLE prefix_amazon_ses ();

CREATE TABLE "AMAZON_SES_events" ();

CREATE INDEX idx_amazon_ses_events ON amazon_ses_bounce_events (amazon_ses_id);

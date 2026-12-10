CREATE TABLE accounts (id integer PRIMARY KEY);
CREATE TABLE account_events (id integer PRIMARY KEY REFERENCES accounts(id));
CREATE TABLE subscriptions (id integer PRIMARY KEY, updated_at timestamptz);

CREATE FUNCTION account_label() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION subscription_label() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;

CREATE FUNCTION record_account_event() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  UPDATE public.accounts SET id = id WHERE id = NEW.id;
  RETURN NEW;
END;
$$;

CREATE TRIGGER record_account_event AFTER INSERT ON account_events
FOR EACH ROW EXECUTE FUNCTION record_account_event();

CREATE MATERIALIZED VIEW account_summary AS SELECT id FROM accounts;
CREATE MATERIALIZED VIEW account_indexed AS SELECT id FROM accounts;
CREATE UNIQUE INDEX account_indexed_id ON account_indexed (id);

CREATE TABLE account_audits (id integer PRIMARY KEY, event_number integer NOT NULL);
CREATE INDEX account_audits_event_number ON account_audits (event_number);
CREATE MATERIALIZED VIEW recent_account_audits AS
SELECT id FROM account_audits WHERE event_number >= 1000;
CREATE UNIQUE INDEX recent_account_audits_id ON recent_account_audits (id);

-- no-mistakes-disable-next-line postgres-column-requires-trigger
CREATE TABLE historical_subscriptions (id integer PRIMARY KEY, updated_at timestamptz);

CREATE MATERIALIZED VIEW report_clock AS SELECT now() AS refreshed_at;

CREATE SCHEMA replay_sample;

CREATE TABLE replay_sample.template (
    id integer PRIMARY KEY,
    visible boolean DEFAULT true
);
CREATE TABLE replay_sample.copy_defaults (LIKE replay_sample.template INCLUDING DEFAULTS);
CREATE TABLE replay_sample.copy_indexes (LIKE replay_sample.template INCLUDING INDEXES);

CREATE TABLE replay_sample.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE replay_sample.events_first PARTITION OF replay_sample.events
    FOR VALUES FROM (1) TO (10);
CREATE INDEX parent_event_idx ON ONLY replay_sample.events (id);
CREATE INDEX first_event_idx ON replay_sample.events_first (id);
ALTER INDEX replay_sample.parent_event_idx ATTACH PARTITION replay_sample.first_event_idx;;;

CREATE VIEW replay_sample.active_rows AS
    SELECT id FROM replay_sample.copy_defaults WHERE visible;
CREATE MATERIALIZED VIEW replay_sample.active_snapshot AS
    SELECT id FROM replay_sample.active_rows WITH NO DATA;

CREATE FUNCTION replay_sample.read_template()
    RETURNS integer LANGUAGE sql RETURN (SELECT min(id) FROM replay_sample.template);
CREATE FUNCTION replay_sample.audit() RETURNS trigger
    LANGUAGE plpgsql AS $body$ BEGIN RETURN NEW; END; $body$;
CREATE TRIGGER audit_copy AFTER INSERT ON replay_sample.copy_indexes
    FOR EACH ROW EXECUTE FUNCTION replay_sample.audit(E'first;second', 007);
COMMENT ON TRIGGER audit_copy ON replay_sample.copy_indexes IS 'copied rows';

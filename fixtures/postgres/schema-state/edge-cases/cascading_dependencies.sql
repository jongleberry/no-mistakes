CREATE TABLE owned_sequence (id serial);
CREATE TABLE uses_sequence (id integer DEFAULT nextval('owned_sequence_id_seq'::regclass));
DROP TABLE owned_sequence CASCADE;

CREATE TABLE trigger_root (id integer) PARTITION BY RANGE (id);
CREATE TABLE trigger_middle PARTITION OF trigger_root DEFAULT PARTITION BY RANGE (id);
CREATE TABLE trigger_leaf PARTITION OF trigger_middle DEFAULT;
CREATE TABLE ordinary_trigger_parent (id integer);
CREATE TABLE trigger_inheritance () INHERITS (ordinary_trigger_parent);
CREATE FUNCTION audit_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER after_insert AFTER INSERT ON ordinary_trigger_parent FOR EACH ROW EXECUTE FUNCTION audit_fn();
CREATE TRIGGER after_insert AFTER INSERT ON trigger_root FOR EACH ROW EXECUTE FUNCTION audit_fn();

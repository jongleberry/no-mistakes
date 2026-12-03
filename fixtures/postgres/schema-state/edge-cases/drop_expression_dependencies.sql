CREATE TABLE target (id integer);
CREATE TABLE defaults (target_id regclass DEFAULT 'target'::regclass);
CREATE TABLE unaffected (id integer);
DROP TABLE target CASCADE;
CREATE SEQUENCE target_seq;
CREATE TABLE checks (id oid CONSTRAINT target_regclass CHECK (id <> 'target_seq'::regclass));
DROP SEQUENCE target_seq CASCADE;

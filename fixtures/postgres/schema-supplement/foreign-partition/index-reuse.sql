CREATE EXTENSION postgres_fdw;
CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE parent_events (id integer) PARTITION BY RANGE (id);
CREATE INDEX parent_events_id_idx ON parent_events (id);

CREATE TABLE early_events (id integer) PARTITION BY RANGE (id);
CREATE INDEX early_events_id_idx ON ONLY early_events (id);
CREATE FOREIGN TABLE early_events_remote PARTITION OF early_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;
ALTER TABLE parent_events ATTACH PARTITION early_events
  FOR VALUES FROM (MINVALUE) TO (100);

CREATE TABLE validated_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE validated_events_local PARTITION OF validated_events
  FOR VALUES FROM (100) TO (200);
CREATE INDEX validated_events_id_idx ON ONLY validated_events (id);
CREATE INDEX validated_events_local_idx ON validated_events_local (id);
ALTER INDEX validated_events_id_idx ATTACH PARTITION validated_events_local_idx;
CREATE FOREIGN TABLE validated_events_remote PARTITION OF validated_events
  FOR VALUES FROM (200) TO (300) SERVER archive;
ALTER TABLE parent_events ATTACH PARTITION validated_events
  FOR VALUES FROM (100) TO (MAXVALUE);

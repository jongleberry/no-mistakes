CREATE TABLE target (id integer PRIMARY KEY);
CREATE TABLE source (target_id integer, local_value bigint);
ALTER TABLE source ADD CONSTRAINT checked_reference
    FOREIGN KEY (target_id) REFERENCES target NOT VALID;
ALTER TABLE source VALIDATE CONSTRAINT checked_reference;
COMMENT ON TABLE source IS 'temporary documentation';
COMMENT ON TABLE source IS NULL;
COMMENT ON COLUMN source.target_id IS 'temporary documentation';
COMMENT ON COLUMN source.target_id IS NULL;

CREATE TABLE no_key (id integer);
CREATE TABLE source_without_key (target_id integer REFERENCES no_key);
CREATE TABLE source_without_target (target_id integer REFERENCES external_target);

-- Fixture starts after the external migrations, so these objects are absent from replay.
CREATE INDEX external_idx ON external_target (id);
COMMENT ON TABLE external_target IS 'external';
COMMENT ON COLUMN external_target.id IS 'external';
ALTER TABLE external_target VALIDATE CONSTRAINT external_key;
ALTER TABLE external_target ALTER COLUMN id SET DEFAULT 5;
ALTER TABLE external_target ALTER COLUMN id DROP NOT NULL;
ALTER TABLE external_target ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY;

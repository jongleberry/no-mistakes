CREATE TABLE topics (
  id uuid PRIMARY KEY
);

CREATE TABLE posts (
  id uuid PRIMARY KEY
);

-- 4.1 Report: the pair is stored, even though entity_id has a foreign key.
CREATE TABLE bad_stored_pair (
  entity_type text,
  entity_id uuid REFERENCES posts (id)
);

-- 4.2 Accept (clean twin): entity_id is GENERATED STORED from real foreign keys.
CREATE TABLE ok_generated_stored_id (
  entity_type text,
  topic_id uuid REFERENCES topics (id),
  post_id uuid REFERENCES posts (id),
  entity_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, post_id)) STORED
);

-- 4.3 Accept (clean twin): entity_id is GENERATED VIRTUAL from real foreign keys.
CREATE TABLE ok_generated_virtual_id (
  entity_type text,
  topic_id uuid REFERENCES topics (id),
  post_id uuid REFERENCES posts (id),
  entity_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, post_id)) VIRTUAL
);

-- 4.4 Accept (clean twin): entity_type is generated.
CREATE TABLE ok_generated_type (
  entity_type text GENERATED ALWAYS AS ('post') STORED,
  entity_id uuid REFERENCES posts (id)
);

-- 4.5 Standalone forbiddenColumns with storedColumnsOnly: stored reported, generated accepted.
CREATE TABLE bad_direct_forbidden (
  id uuid PRIMARY KEY,
  legacy_flag text
);

CREATE TABLE ok_generated_forbidden (
  id uuid PRIMARY KEY,
  legacy_flag text GENERATED ALWAYS AS ('derived') STORED
);

-- 4.6 matchColumnPattern with storedColumnsOnly: generated *_minor_units skipped.
CREATE TABLE ok_generated_minor_units (
  id uuid PRIMARY KEY,
  base_amount bigint,
  total_minor_units bigint GENERATED ALWAYS AS (base_amount * 100) STORED
);

CREATE TABLE entities (
  entity_key text PRIMARY KEY
);

CREATE TABLE records (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  account_key text,
  external_key varchar(64),
  linked_key text REFERENCES entities (entity_key),
  lease_key text,
  count_key integer,
  tag_keys text[],
  meta_key jsonb,
  title text
);

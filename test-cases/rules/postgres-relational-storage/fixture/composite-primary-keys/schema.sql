-- The tables from issue #8653.
CREATE TABLE composite_pk (left_id uuid, right_id uuid, PRIMARY KEY (left_id, right_id));
CREATE TABLE generated_pk (owner_id uuid PRIMARY KEY DEFAULT uuidv7());
CREATE TABLE text_pk (entity_key text PRIMARY KEY);
CREATE TABLE text_array (entity_key text[]);
CREATE TABLE control (work_key text);

CREATE DOMAIN user_id AS uuid;

CREATE TABLE tenants (id uuid PRIMARY KEY DEFAULT gen_random_uuid());
CREATE TABLE posts (id uuid PRIMARY KEY DEFAULT gen_random_uuid());
CREATE TABLE tags (id uuid PRIMARY KEY DEFAULT gen_random_uuid());

CREATE TABLE documents (
  tenant_id uuid REFERENCES tenants (id),
  id uuid DEFAULT uuidv7(),
  PRIMARY KEY (tenant_id, id)
);

-- Every member is in a single-column foreign key.
CREATE TABLE post_tags (
  post_id uuid REFERENCES posts (id),
  tag_id uuid REFERENCES tags (id),
  PRIMARY KEY (post_id, tag_id)
);

-- Both members are in one multi-column foreign key.
CREATE TABLE document_pins (
  tenant_id uuid,
  document_id uuid,
  PRIMARY KEY (tenant_id, document_id),
  FOREIGN KEY (tenant_id, document_id) REFERENCES documents (tenant_id, id)
);

-- A foreign key that is not validated still counts.
CREATE TABLE post_readers (
  post_id uuid,
  tag_id uuid REFERENCES tags (id),
  PRIMARY KEY (post_id, tag_id)
);
ALTER TABLE post_readers
  ADD CONSTRAINT post_readers_post_id_fkey FOREIGN KEY (post_id) REFERENCES posts (id) NOT VALID;

-- Only one member has a foreign key.
CREATE TABLE post_likes (
  post_id uuid REFERENCES posts (id),
  actor_id uuid,
  PRIMARY KEY (post_id, actor_id)
);

-- The key and the foreign key are added after the table.
CREATE TABLE late_keys (post_id uuid NOT NULL, viewer_id uuid NOT NULL);
ALTER TABLE late_keys ADD CONSTRAINT late_keys_pkey PRIMARY KEY (post_id, viewer_id);
ALTER TABLE late_keys ADD CONSTRAINT late_keys_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id);

-- The key adopts an index.
CREATE TABLE indexed_keys (first_id uuid NOT NULL, second_id uuid NOT NULL);
CREATE UNIQUE INDEX indexed_keys_index ON indexed_keys (first_id, second_id);
ALTER TABLE indexed_keys ADD CONSTRAINT indexed_keys_pkey PRIMARY KEY USING INDEX indexed_keys_index;

-- A dropped foreign key no longer backs the member.
CREATE TABLE dropped_reference (
  post_id uuid,
  tag_id uuid REFERENCES tags (id),
  PRIMARY KEY (post_id, tag_id),
  CONSTRAINT dropped_reference_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id)
);
ALTER TABLE dropped_reference DROP CONSTRAINT dropped_reference_post_fkey;

-- A table's own id in a partitioned table's key has a generator.
CREATE TABLE events (
  id uuid DEFAULT uuidv7(),
  created_at timestamptz,
  PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);
CREATE TABLE events_2026 PARTITION OF events FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');

-- The same shape without a generator is reported once, on the parent.
CREATE TABLE audit_entries (
  id uuid,
  created_at timestamptz,
  PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);
CREATE TABLE audit_entries_2026 PARTITION OF audit_entries
  FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');

-- Recognized generators.
CREATE TABLE random_members (
  id uuid DEFAULT gen_random_uuid(),
  other_id uuid DEFAULT pg_catalog.uuidv7(),
  shifted_id uuid DEFAULT uuidv7('1 hour'::interval),
  PRIMARY KEY (id, other_id, shifted_id)
);
CREATE TABLE identity_members (
  tenant_id uuid REFERENCES tenants (id),
  number bigint GENERATED ALWAYS AS IDENTITY,
  PRIMARY KEY (tenant_id, number)
);

-- Defaults the generator check does not recognize.
CREATE SEQUENCE ticket_numbers;
CREATE TABLE unrecognized_defaults (
  extension_id uuid DEFAULT uuid_generate_v4(),
  custom_id uuid DEFAULT custom_uuid(),
  cast_id uuid DEFAULT gen_random_uuid()::uuid,
  literal_id uuid DEFAULT '00000000-0000-0000-0000-000000000000',
  setting_id uuid DEFAULT current_setting('app.tenant_id')::uuid,
  number bigint DEFAULT nextval('ticket_numbers'),
  PRIMARY KEY (extension_id, custom_id, cast_id, literal_id, setting_id, number)
);

-- A stored generated column is not a generator.
CREATE TABLE derived_members (
  post_id uuid REFERENCES posts (id),
  copy_id uuid GENERATED ALWAYS AS (post_id) STORED,
  PRIMARY KEY (post_id, copy_id)
);

-- A unique constraint does not say what a member refers to.
CREATE TABLE unique_covered (
  account_id uuid,
  seat_id uuid REFERENCES tags (id),
  PRIMARY KEY (account_id, seat_id),
  UNIQUE (account_id),
  UNIQUE (seat_id)
);

-- Members that are not identifiers.
CREATE TABLE plain_members (
  name text,
  starts_at timestamptz,
  position integer,
  PRIMARY KEY (name, starts_at, position)
);

-- Encoded ids: by type, and by name on a text column but not on an array.
CREATE TABLE encoded_members (
  user_ref user_id,
  work_key varchar(64),
  entity_key text[],
  PRIMARY KEY (user_ref, work_key, entity_key)
);

-- An INCLUDE column is not a key member.
CREATE TABLE included_columns (
  post_id uuid REFERENCES posts (id),
  tag_id uuid REFERENCES tags (id),
  payload_id uuid,
  PRIMARY KEY (post_id, tag_id) INCLUDE (payload_id)
);

-- Reviewed members.
CREATE TABLE external_pairs (source_id uuid, target_id uuid, PRIMARY KEY (source_id, target_id));
CREATE TABLE mirror_alpha (upstream_id uuid, shard_id uuid, PRIMARY KEY (upstream_id, shard_id));

CREATE TABLE suppressed_pairs (
  -- no-mistakes-disable-next-line postgres-relational-storage
  first_id uuid,
  second_id uuid, -- no-mistakes-disable-line postgres-relational-storage
  PRIMARY KEY (first_id, second_id)
);

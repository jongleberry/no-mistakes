CREATE TABLE comments (
  id uuid,
  target_type text,
  target_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE bookmarks (
  id uuid,
  item_type text,
  item_id uuid,
  owner_type text,
  owner_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE attachments (
  id uuid,
  tenant_id uuid,
  parent_type text,
  parent_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE notes (
  id uuid,
  source_type text,
  source_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE reminders (
  id uuid,
  kind_type text,
  widget_id uuid,
  _type text,
  _id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE audit_entries (
  id uuid,
  subject_type text,
  subject_id uuid,
  actor_type text,
  actor_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE events_parent (
  id uuid,
  ref_type text,
  ref_id uuid,
  PRIMARY KEY (id)
) PARTITION BY RANGE (id);

CREATE TABLE custom_links (
  id uuid,
  target_kind text,
  target_ref uuid,
  PRIMARY KEY (id)
);

CREATE TABLE widgets (
  id uuid,
  tenant_id uuid
);

CREATE TABLE source_types (
  code text
);

CREATE TABLE events_leaf PARTITION OF events_parent DEFAULT;

ALTER TABLE widgets ADD UNIQUE (tenant_id, id);
ALTER TABLE widgets ADD UNIQUE (id);
ALTER TABLE source_types ADD UNIQUE (code);
ALTER TABLE bookmarks ADD CONSTRAINT bookmarks_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES widgets (id) ON DELETE CASCADE;
ALTER TABLE attachments ADD CONSTRAINT attachments_tenant_parent_fkey FOREIGN KEY (tenant_id, parent_id) REFERENCES widgets (tenant_id, id) ON DELETE CASCADE;
ALTER TABLE notes ADD CONSTRAINT notes_source_type_fkey FOREIGN KEY (source_type) REFERENCES source_types (code) ON DELETE RESTRICT;

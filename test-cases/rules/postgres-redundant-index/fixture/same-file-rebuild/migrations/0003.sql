-- Rebuild audit_entries: the drop belongs to the old table.
DROP TABLE IF EXISTS audit_entries;
CREATE TABLE audit_entries (
  id uuid,
  entry text
);
ALTER TABLE audit_entries ADD CONSTRAINT audit_entries_id_entry_key UNIQUE (id, entry);
CREATE INDEX audit_entries_id_idx ON audit_entries (id);

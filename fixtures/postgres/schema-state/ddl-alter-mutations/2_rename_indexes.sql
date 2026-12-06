CREATE SCHEMA app_index_ddl;
SET search_path TO app_index_ddl;

CREATE TABLE indexed (id bigint, payload text, rev integer);
CREATE UNIQUE INDEX candidate_pk ON indexed (id) INCLUDE (payload);
ALTER INDEX candidate_pk RENAME TO "PK Candidate";
ALTER TABLE indexed ADD CONSTRAINT indexed_pk PRIMARY KEY USING INDEX "PK Candidate";
ALTER INDEX indexed_pk RENAME TO "Primary renamed";
CREATE UNIQUE INDEX candidate_rev ON indexed (rev);
ALTER TABLE indexed ADD UNIQUE USING INDEX candidate_rev DEFERRABLE INITIALLY DEFERRED;
ALTER INDEX IF EXISTS app_index_ddl.candidate_rev RENAME TO final_rev;
ALTER INDEX IF EXISTS app_index_ddl.absent RENAME TO absent_new;
CREATE INDEX "PK Candidate" ON indexed (payload);

CREATE TABLE persistent_indexes (id bigint);
CREATE INDEX shared_name ON persistent_indexes (id);
CREATE TEMP TABLE temporary_indexes (id bigint);
CREATE INDEX shared_name ON temporary_indexes (id);
ALTER INDEX shared_name RENAME TO temporary_name;

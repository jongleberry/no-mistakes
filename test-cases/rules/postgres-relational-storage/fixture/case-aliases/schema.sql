CREATE TABLE valid_threads (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE NULL END) STORED,
  unlisted_root_id uuid GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE NULL END) STORED
);

ALTER TABLE valid_threads
  ADD CONSTRAINT valid_threads_parent_fkey FOREIGN KEY (parent_id) REFERENCES valid_threads (root_id);

CREATE TABLE valid_omitted_else (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id END) STORED
);

ALTER TABLE valid_omitted_else
  ADD CONSTRAINT valid_omitted_else_parent_fkey FOREIGN KEY (parent_id) REFERENCES valid_omitted_else (root_id);

CREATE TABLE valid_is_not_null (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NOT NULL THEN NULL::uuid ELSE id END) STORED
);

ALTER TABLE valid_is_not_null
  ADD CONSTRAINT valid_is_not_null_parent_fkey FOREIGN KEY (parent_id) REFERENCES valid_is_not_null (root_id);

CREATE TABLE miss_no_fk (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE NULL END) STORED
);

CREATE TABLE miss_unvalidated_fk (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE NULL END) STORED
);

ALTER TABLE miss_unvalidated_fk
  ADD CONSTRAINT miss_unvalidated_fk_parent_fkey FOREIGN KEY (parent_id) REFERENCES miss_unvalidated_fk (root_id) NOT VALID;

CREATE TABLE miss_composite_pk (
  tenant_id uuid NOT NULL,
  id uuid NOT NULL,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE NULL END) STORED,
  PRIMARY KEY (tenant_id, id)
);

ALTER TABLE miss_composite_pk
  ADD CONSTRAINT miss_composite_pk_parent_fkey FOREIGN KEY (parent_id) REFERENCES miss_composite_pk (root_id);

CREATE TABLE miss_unrecognized_else (
  id uuid PRIMARY KEY,
  parent_id uuid,
  root_id uuid UNIQUE GENERATED ALWAYS AS (CASE WHEN parent_id IS NULL THEN id ELSE parent_id END) STORED
);

ALTER TABLE miss_unrecognized_else
  ADD CONSTRAINT miss_unrecognized_else_parent_fkey FOREIGN KEY (parent_id) REFERENCES miss_unrecognized_else (root_id);

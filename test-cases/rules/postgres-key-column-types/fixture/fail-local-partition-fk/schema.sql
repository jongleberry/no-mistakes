CREATE TABLE partitioned_parent (
  id uuid,
  external_id text,
  CONSTRAINT partitioned_parent_pkey PRIMARY KEY (id)
) PARTITION BY RANGE (id);

CREATE TABLE external_objects (
  id text
);

CREATE TABLE partitioned_leaf PARTITION OF partitioned_parent DEFAULT;

ALTER TABLE external_objects ADD UNIQUE (id);
ALTER TABLE partitioned_leaf ADD CONSTRAINT partitioned_leaf_external_fkey FOREIGN KEY (external_id) REFERENCES external_objects (id);

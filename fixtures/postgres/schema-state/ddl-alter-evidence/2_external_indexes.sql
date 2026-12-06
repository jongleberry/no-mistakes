CREATE UNIQUE INDEX external_primary_idx ON promoting_primary (id);
CREATE UNIQUE INDEX external_unique_idx ON promoting_unique (code);
CREATE INDEX external_idx ON unrelated_index_owner (id);
CREATE INDEX external_conditional_idx ON unrelated_index_owner (id);

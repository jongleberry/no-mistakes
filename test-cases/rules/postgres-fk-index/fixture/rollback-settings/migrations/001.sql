CREATE TABLE jobs (id bigint, state text);
CREATE INDEX jobs_state ON jobs (state);

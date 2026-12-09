CREATE TYPE "jobState" AS ENUM ('queued', 'done');
CREATE FUNCTION "rankJobState"(state "jobState") RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
CREATE TABLE job_rows (
    id bigint NOT NULL,
    state "jobState"
);
CREATE VIEW "JobRowIds" AS SELECT id FROM job_rows;
CREATE MATERIALIZED VIEW "JobRowSummary" AS SELECT id FROM job_rows;

CREATE TYPE public.report_types AS ENUM ('daily');

CREATE TABLE keyed (
  kind report_types,
  PRIMARY KEY (kind)
);

CREATE TABLE empty_key (
  id uuid NOT NULL
);

CREATE TABLE partial (
  id uuid NOT NULL,
  note text,
  owner_id uuid NOT NULL
);

CREATE TABLE "audit.events" (
  id uuid
);

CREATE FUNCTION fn_touch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;

ALTER TABLE "audit.events" ADD UNIQUE (id);
ALTER TABLE partial ADD CONSTRAINT partial_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES "audit.events" (id) ON DELETE CASCADE;

CREATE TRIGGER touch_column BEFORE UPDATE OF note ON partial FOR EACH ROW EXECUTE FUNCTION fn_touch();
CREATE TRIGGER guarded BEFORE UPDATE ON partial FOR EACH ROW WHEN (OLD.note IS DISTINCT FROM NEW.note) EXECUTE FUNCTION fn_touch();

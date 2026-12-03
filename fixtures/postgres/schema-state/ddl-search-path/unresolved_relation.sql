CREATE TABLE public.before_external_ddl (id integer);
CREATE POLICY visible ON external_copy.baseline USING (true);
ALTER TABLE external_copy.baseline DISABLE TRIGGER USER;
CREATE TABLE public.after_external_ddl (id integer);

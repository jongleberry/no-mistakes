CREATE INDEX audit_id_idx ON public.audit (id);
ALTER TABLE audit DROP COLUMN note;
DROP TABLE base;
CREATE INDEX other_idx ON public.other (id);

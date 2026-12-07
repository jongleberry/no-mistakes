CREATE INDEX IF NOT EXISTS audit_id_idx ON public.audit (id);
CREATE INDEX IF NOT EXISTS other_idx ON public.other (id);
CREATE INDEX IF NOT EXISTS gone_idx ON public.gone (id);
CREATE INDEX IF NOT EXISTS audit_missing_idx ON public.audit (id);

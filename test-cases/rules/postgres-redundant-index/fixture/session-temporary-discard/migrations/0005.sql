CREATE INDEX IF NOT EXISTS audit_suspended_idx ON audit (id);
CREATE INDEX IF NOT EXISTS audit_qualified_idx ON public.audit (id);
CREATE INDEX IF NOT EXISTS audit_tracked_idx ON audit (id);

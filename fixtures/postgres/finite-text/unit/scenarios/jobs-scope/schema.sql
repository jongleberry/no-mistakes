CREATE TABLE jobs (
  scope text,
  tenant_id uuid
);

ALTER TABLE jobs ADD CONSTRAINT ck CHECK ((((scope = 'global'::text) AND (tenant_id IS NULL)) OR ((scope = 'tenant'::text) AND (tenant_id IS NOT NULL))));

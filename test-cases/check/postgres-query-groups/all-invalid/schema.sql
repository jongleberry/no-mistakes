CREATE TABLE public.accounts (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL,
  created_at timestamptz
);

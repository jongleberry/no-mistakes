CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN audit.quantity AS integer;
CREATE VIEW public.quantities AS SELECT NULL::public._quantity AS amount;
CREATE VIEW audit.quantities AS SELECT NULL::audit._quantity AS amount;
DROP TYPE public.quantity CASCADE;

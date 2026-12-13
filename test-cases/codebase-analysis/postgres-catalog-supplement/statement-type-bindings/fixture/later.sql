CREATE TABLE public.members (owner_id member_key, payer_id member_key);
SET search_path TO audit, public;
ALTER TABLE public.members ALTER COLUMN payer_id TYPE member_key;

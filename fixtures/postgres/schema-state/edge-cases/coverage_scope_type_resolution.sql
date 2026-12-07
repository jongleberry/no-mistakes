CREATE TYPE public.scope_status AS ENUM ('created');
CREATE TABLE public.scope_owner (id integer);
CREATE TABLE public.scope_membership (id integer, status text);
CREATE TABLE public.scope_proven (id integer, status text);
CREATE INDEX scope_owner_id_idx ON public.scope_owner (id);

SELECT set_config('search_path', 'public' || '', false);
ALTER TABLE public.scope_membership ALTER COLUMN status TYPE scope_status USING status::scope_status;
ALTER TABLE public.scope_proven ALTER COLUMN status TYPE public.scope_status USING status::public.scope_status;
ALTER TABLE public.scope_membership ADD COLUMN pending scope_status;
ALTER TABLE public.scope_proven ADD COLUMN pending public.scope_status;
CREATE TABLE public.scope_skipped (status scope_status);
CREATE TABLE public.scope_retained (status public.scope_status);
ALTER TABLE IF EXISTS public.scope_absent DISABLE TRIGGER ALL;
ALTER TABLE ONLY public.scope_owner DISABLE TRIGGER USER;

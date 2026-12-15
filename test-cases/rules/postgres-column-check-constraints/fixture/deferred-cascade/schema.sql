CREATE DOMAIN public.item_id AS integer;
CREATE FUNCTION public.valid_id(public.item_id) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE TYPE public.token AS ENUM ('ok');
CREATE FUNCTION public.compare_token(public.token, integer) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN via_op.item_id AS integer; SELECT true';
CREATE OPERATOR public.+ (FUNCTION = public.compare_token, LEFTARG = public.token, RIGHTARG = integer);
CREATE FUNCTION public.cast_token(public.token) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN via_cast.item_id AS integer; SELECT true';
CREATE CAST (public.token AS boolean) WITH FUNCTION public.cast_token(public.token);
CREATE TABLE public.seed (code public.token);
INSERT INTO public.seed VALUES ('ok');
ALTER TABLE public.seed ADD CONSTRAINT via_op CHECK (code OPERATOR(public.+) 1) NOT VALID;
CREATE SCHEMA via_op;
SET search_path TO via_op, public;
ALTER TABLE public.seed VALIDATE CONSTRAINT via_op;
CREATE TABLE public.via_op_items (
    id integer, item_count integer, other_count integer CHECK (other_count >= 0),
    CHECK (item_count >= 0 AND public.valid_id(id::item_id) > 0)
);
ALTER TABLE public.seed ADD CONSTRAINT via_cast CHECK (code::boolean) NOT VALID;
CREATE SCHEMA via_cast;
SET search_path TO via_cast, public;
ALTER TABLE public.seed VALIDATE CONSTRAINT via_cast;
CREATE TABLE public.via_cast_items (
    id integer, item_count integer, other_count integer CHECK (other_count >= 0),
    CHECK (item_count >= 0 AND public.valid_id(id::item_id) > 0)
);
DROP FUNCTION public.valid_id(public.item_id) CASCADE;
CREATE TABLE public.renamed_items (
    id integer, item_count integer,
    CHECK (item_count >= 0 AND (id OPERATOR(public.+) 1))
);
ALTER FUNCTION public.same_int(integer, integer) RENAME TO same_integer;

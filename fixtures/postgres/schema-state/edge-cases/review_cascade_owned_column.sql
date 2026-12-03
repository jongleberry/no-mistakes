CREATE TABLE public.sequence_owner (id integer, payload text);
CREATE SEQUENCE public.owned_id OWNED BY public.sequence_owner.id;
CREATE TABLE public.uses_sequence (
    id integer DEFAULT nextval('public.owned_id'),
    CONSTRAINT sequence_check CHECK ('public.owned_id'::regclass IS NOT NULL)
);
CREATE TABLE public.has_row_type (id integer);
CREATE TABLE public.uses_row_type (payload text DEFAULT ('{}'::public.has_row_type[])::text);
CREATE TABLE public.safe_default (id integer DEFAULT 1);
ALTER TABLE public.sequence_owner DROP COLUMN id CASCADE;
DROP TABLE public.has_row_type CASCADE;

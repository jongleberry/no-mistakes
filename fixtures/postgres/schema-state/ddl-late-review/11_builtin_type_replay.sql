CREATE TABLE public.omitted_column_parent (id integer);
DO $do$
BEGIN
    IF current_setting('application_name') = 'add_extra' THEN
        EXECUTE 'ALTER TABLE public.omitted_column_parent ADD COLUMN extra integer';
    END IF;
END;
$do$;
CREATE TABLE public.omitted_column_child () INHERITS (public.omitted_column_parent);
ALTER TABLE public.omitted_column_parent ALTER COLUMN id TYPE bigint;

CREATE TABLE public.builtin_type_replay (
    fixed character varying(3),
    flags bit(4),
    quantity numeric(8),
    starts_at timestamp,
    local_time time
);
SELECT set_config('search_path', 'public' || '', false);
ALTER TABLE public.builtin_type_replay
    ALTER COLUMN fixed TYPE character varying(7),
    ALTER COLUMN flags TYPE bit(5),
    ALTER COLUMN quantity TYPE numeric(6,-2),
    ALTER COLUMN starts_at TYPE timestamp(3) without time zone,
    ALTER COLUMN local_time TYPE time(2) without time zone;

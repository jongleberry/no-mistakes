CREATE TYPE public.view_tail_partition_enum AS ENUM ('a', 'b');
CREATE TABLE public.view_tail_partition_0 (phase public.view_tail_partition_enum)
PARTITION BY RANGE (phase);
CREATE TABLE public.view_tail_partition_1 PARTITION OF public.view_tail_partition_0
FOR VALUES FROM ('a') TO ('b') PARTITION BY RANGE (phase);
CREATE TABLE public.view_tail_partition_2 PARTITION OF public.view_tail_partition_1 DEFAULT;
CREATE MATERIALIZED VIEW public.view_tail_enum_materialized AS
SELECT 'a'::public.view_tail_partition_enum AS value;
DROP TYPE public.view_tail_partition_enum CASCADE;

CREATE TYPE public.view_tail_ordered_enum AS ENUM ('start', 'end');
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER TYPE public.view_tail_ordered_enum ADD VALUE ''anchor'' BEFORE ''end''';
    ELSE
        EXECUTE 'ALTER TYPE public.view_tail_ordered_enum ADD VALUE ''anchor'' AFTER ''end''';
    END IF;
END
$$;
ALTER TYPE public.view_tail_ordered_enum ADD VALUE 'new' BEFORE 'anchor';

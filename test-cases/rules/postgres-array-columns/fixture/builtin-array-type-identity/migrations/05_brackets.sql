CREATE TYPE public._uuid AS ENUM ('ink', 'chalk');
CREATE TABLE public.samples (
    ids pg_catalog._uuid[],
    plain uuid[],
    converted integer[],
    shades public._uuid[]
);
ALTER TABLE public.samples ALTER COLUMN converted TYPE pg_catalog._uuid[] USING NULL::uuid[];

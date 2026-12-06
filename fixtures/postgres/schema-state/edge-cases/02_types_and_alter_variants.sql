SELECT pg_catalog.set_config('search_path', 'public', false);

CREATE TABLE type_showcase (
  id smallserial PRIMARY KEY,
  c_small smallint,
  c_real real,
  c_double double precision,
  c_bytea bytea,
  c_uuid uuid,
  c_json json,
  c_jsonb jsonb,
  c_date date,
  c_time time with time zone,
  c_time_plain time(3) without time zone,
  c_interval interval,
  c_char char(4),
  c_num numeric,
  c_num_p numeric(10),
  c_arr text[],
  c_custom public.my_domain,
  c_always bigint GENERATED ALWAYS AS IDENTITY,
  c_note text DEFAULT 'hi',
  c_matrix integer[][],
  c_interval_mod interval day to second(3),
  c_interval_precision interval(3),
  c_custom_quoted "CaseSchema"."Case""Type",
  c_float_default float,
  c_float_low float(24),
  c_float_high float(25)
);

ALTER TABLE type_showcase ALTER COLUMN c_note DROP DEFAULT;
ALTER TABLE type_showcase ALTER COLUMN c_small ADD GENERATED ALWAYS AS IDENTITY (SEQUENCE NAME public.c_small_seq);
ALTER SEQUENCE public.c_small_seq OWNER TO CURRENT_USER;
COMMENT ON COLUMN public.type_showcase.c_note IS NULL;

CREATE TABLE parent_part (
  id bigint NOT NULL,
  region text NOT NULL
) PARTITION BY LIST (region);

CREATE TABLE child_part PARTITION OF parent_part FOR VALUES IN ('us');
CREATE TABLE child_inherit (extra text) INHERITS (type_showcase);
CREATE TABLE ctas_table AS SELECT id FROM type_showcase;

CREATE TABLE alter_parent (v bigint);
CREATE TABLE alter_targets (
  id bigint PRIMARY KEY,
  v integer
);
ALTER TABLE alter_targets ALTER COLUMN v TYPE bigint;
ALTER TABLE alter_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE alter_targets ENABLE TRIGGER ALL;
ALTER TABLE alter_targets DROP CONSTRAINT alter_targets_pkey;
ALTER TABLE alter_targets INHERIT alter_parent;
ALTER TABLE alter_targets RENAME TO alter_targets_renamed;

CREATE TABLE fk_parent (id bigint PRIMARY KEY);
CREATE TABLE fk_child (id bigint PRIMARY KEY, parent_id bigint REFERENCES fk_parent);
DROP TABLE fk_parent CASCADE;

CREATE INDEX idx_drop_qual ON public.type_showcase (c_uuid);
DROP INDEX public.idx_drop_qual;

CREATE TABLE "Order" (
  id bigint PRIMARY KEY,
  "user" text UNIQUE
);

CREATE TABLE quote_keys (
  "left" integer UNIQUE,
  email text UNIQUE
);

CREATE SCHEMA app_diff_5688;
SET search_path = app_diff_5688, pg_catalog;

CREATE TYPE app_diff_5688.order_status AS ENUM ('pending', 'paid', 'shipped');

CREATE TABLE qualified_types (
  id pg_catalog.int4 PRIMARY KEY,
  big_id pg_catalog.int8 NOT NULL DEFAULT 0,
  small_id pg_catalog.int2 NOT NULL DEFAULT 1,
  active pg_catalog.bool NOT NULL DEFAULT true,
  ratio pg_catalog.float4 NOT NULL DEFAULT 0.5,
  score pg_catalog.float8 NOT NULL DEFAULT 1.25,
  label pg_catalog.text NOT NULL DEFAULT 'ok'::text,
  code pg_catalog.varchar(40) NOT NULL DEFAULT ''::character varying,
  fixed_code pg_catalog.bpchar(4) NOT NULL DEFAULT 'abcd'::bpchar,
  raw_bpchar pg_catalog.bpchar,
  amount pg_catalog.numeric(10) NOT NULL DEFAULT 0,
  precise_amount pg_catalog.numeric(10, 2) NOT NULL DEFAULT 0,
  created_at pg_catalog.timestamptz(3) NOT NULL DEFAULT now(),
  recorded_at pg_catalog.timestamp NOT NULL DEFAULT now(),
  open_at pg_catalog.time(2),
  tz_open_at pg_catalog.timetz,
  external_id pg_catalog.uuid NOT NULL,
  bits pg_catalog.bit(4),
  varbits pg_catalog.varbit(8),
  tags pg_catalog.int4[],
  internal_tags pg_catalog._int4,
  status app_diff_5688.order_status NOT NULL DEFAULT 'pending'::app_diff_5688.order_status
);

CREATE TABLE unqualified_types (
  id serial PRIMARY KEY,
  big_id bigint NOT NULL DEFAULT 0,
  small_id smallint NOT NULL DEFAULT 1,
  active boolean NOT NULL DEFAULT true,
  ratio real NOT NULL DEFAULT 0.5,
  score double precision NOT NULL DEFAULT 1.25,
  label text NOT NULL DEFAULT 'ok'::text,
  code varchar(40) NOT NULL DEFAULT ''::character varying,
  fixed_code character(4) NOT NULL DEFAULT 'abcd'::bpchar,
  amount numeric(10) NOT NULL DEFAULT 0,
  precise_amount numeric(10, 2) NOT NULL DEFAULT 0,
  created_at timestamptz(3) NOT NULL DEFAULT now(),
  recorded_at timestamp NOT NULL DEFAULT now(),
  open_at time(2),
  tz_open_at timetz,
  external_id uuid NOT NULL,
  bits bit(4),
  varbits bit varying(8),
  tags integer[],
  status app_diff_5688.order_status NOT NULL DEFAULT 'pending'::app_diff_5688.order_status
);

CREATE UNIQUE INDEX qualified_types_id_default_opclass_idx
  ON qualified_types (id pg_catalog.int4_ops);
CREATE UNIQUE INDEX qualified_types_code_default_opclass_idx
  ON qualified_types (code text_ops);
CREATE INDEX qualified_types_status_default_opclass_idx
  ON qualified_types (status pg_catalog.enum_ops);
CREATE INDEX qualified_types_tags_default_opclass_idx
  ON qualified_types (tags array_ops);
CREATE INDEX qualified_types_label_pattern_opclass_idx
  ON qualified_types (label text_pattern_ops);
CREATE INDEX qualified_types_code_varchar_opclass_idx
  ON qualified_types (code varchar_ops);

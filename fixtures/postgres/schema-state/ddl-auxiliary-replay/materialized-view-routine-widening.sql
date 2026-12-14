CREATE TABLE public.jobs (id integer, active boolean);
CREATE DOMAIN public.my_id AS bigint;

-- 1. Unique widening cases
CREATE FUNCTION public.is_active(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.sole_bigint AS
    SELECT count(*) FILTER (WHERE public.is_active(1)) AS total FROM public.jobs;

CREATE FUNCTION public.accept_int(value integer) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.smallint_to_int AS
    SELECT count(*) FILTER (WHERE public.accept_int(1::smallint)) AS total FROM public.jobs;

CREATE FUNCTION public.accept_num(value numeric) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.int_to_numeric AS
    SELECT count(*) FILTER (WHERE public.accept_num(1)) AS total FROM public.jobs;

CREATE FUNCTION public.accept_defaulted(value bigint, flag boolean DEFAULT true) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN flag AND value > 0;
CREATE MATERIALIZED VIEW public.widened_defaulted AS
    SELECT count(*) FILTER (WHERE public.accept_defaulted(1)) AS total FROM public.jobs;

CREATE FUNCTION public.mixed_overloads(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.mixed_overloads(value boolean) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value;
CREATE MATERIALIZED VIEW public.widened_over_incompatible AS
    SELECT count(*) FILTER (WHERE public.mixed_overloads(1)) AS total FROM public.jobs;

CREATE FUNCTION public.prefer_float(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.prefer_float(value double precision) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.preferred_double AS
    SELECT count(*) FILTER (WHERE public.prefer_float(1)) AS total FROM public.jobs;

CREATE FUNCTION public.tiebreak_exact(a integer, b bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN a < b;
CREATE FUNCTION public.tiebreak_exact(a bigint, b bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN a < b;
CREATE MATERIALIZED VIEW public.exact_count_tiebreak AS
    SELECT count(*) FILTER (WHERE public.tiebreak_exact(1, 2)) AS total FROM public.jobs;

CREATE FUNCTION public.str_widen(label text) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN label <> '';
CREATE MATERIALIZED VIEW public.varchar_to_text AS
    SELECT count(*) FILTER (WHERE public.str_widen('ok'::varchar)) AS total FROM public.jobs;

CREATE FUNCTION public.date_widen(ts timestamptz) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN ts IS NOT NULL;
CREATE MATERIALIZED VIEW public.date_to_timestamptz AS
    SELECT count(*) FILTER (WHERE public.date_widen('2026-01-01'::date)) AS total FROM public.jobs;

CREATE FUNCTION public.net_widen(addr inet) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN addr IS NOT NULL;
CREATE MATERIALIZED VIEW public.cidr_to_inet AS
    SELECT count(*) FILTER (WHERE public.net_widen('10.0.0.0/8'::cidr)) AS total FROM public.jobs;

CREATE FUNCTION public.oid_widen(id oid) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN id > 0;
CREATE MATERIALIZED VIEW public.int_to_oid AS
    SELECT count(*) FILTER (WHERE public.oid_widen(1)) AS total FROM public.jobs;

-- 2. Incompatible arguments (must remain unbound)
CREATE FUNCTION public.narrow_only(value integer) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.narrow_rejected AS
    SELECT count(*) FILTER (WHERE public.narrow_only(1::bigint)) AS total FROM public.jobs;

CREATE MATERIALIZED VIEW public.bool_rejected AS
    SELECT count(*) FILTER (WHERE public.is_active(true)) AS total FROM public.jobs;

CREATE MATERIALIZED VIEW public.text_rejected AS
    SELECT count(*) FILTER (WHERE public.is_active('1'::text)) AS total FROM public.jobs;

-- 3. Ambiguous overloads (must remain unbound)
CREATE FUNCTION public.ambig_num(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.ambig_num(value numeric) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.ambiguous_numeric AS
    SELECT count(*) FILTER (WHERE public.ambig_num(1)) AS total FROM public.jobs;

CREATE FUNCTION public.ambig_pref(value double precision) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.ambig_pref(value oid) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.ambiguous_preferred AS
    SELECT count(*) FILTER (WHERE public.ambig_pref(1)) AS total FROM public.jobs;

CREATE FUNCTION public.ambig_reg(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.ambig_reg(value regclass) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value IS NOT NULL;
CREATE MATERIALIZED VIEW public.ambiguous_regclass AS
    SELECT count(*) FILTER (WHERE public.ambig_reg(1)) AS total FROM public.jobs;

CREATE FUNCTION public.ambig_exact(a integer, b bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN a < b;
CREATE FUNCTION public.ambig_exact(a bigint, b integer) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN a < b;
CREATE MATERIALIZED VIEW public.ambiguous_exact_tie AS
    SELECT count(*) FILTER (WHERE public.ambig_exact(1, 2)) AS total FROM public.jobs;

CREATE FUNCTION public.ambig_default(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.ambig_default(value bigint, flag boolean DEFAULT true) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN flag;
CREATE MATERIALIZED VIEW public.ambiguous_default_tie AS
    SELECT count(*) FILTER (WHERE public.ambig_default(1)) AS total FROM public.jobs;

-- 4. Soundness guards (must remain unbound)
CREATE FUNCTION public.poly_guard(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.poly_guard(value anyelement) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value IS NOT NULL;
CREATE MATERIALIZED VIEW public.polymorphic_guarded AS
    SELECT count(*) FILTER (WHERE public.poly_guard(1)) AS total FROM public.jobs;

CREATE FUNCTION public.domain_guard(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.domain_guard(value public.my_id) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.domain_guarded AS
    SELECT count(*) FILTER (WHERE public.domain_guard(1)) AS total FROM public.jobs;

CREATE FUNCTION public.variadic_guard(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE FUNCTION public.variadic_guard(VARIADIC items bigint[]) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN true;
CREATE MATERIALIZED VIEW public.variadic_guarded AS
    SELECT count(*) FILTER (WHERE public.variadic_guard(1)) AS total FROM public.jobs;

CREATE FUNCTION public.opaque_guard(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
DO $$
BEGIN
    IF current_setting('app.extra_overload', true) = 'yes' THEN
        CREATE OR REPLACE FUNCTION public.opaque_guard(value integer) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
    END IF;
END
$$;
CREATE MATERIALIZED VIEW public.opaque_guarded AS
    SELECT count(*) FILTER (WHERE public.opaque_guard(1)) AS total FROM public.jobs;

CREATE MATERIALIZED VIEW public.mixed_calls_unbound AS
    SELECT count(*) FILTER (WHERE public.is_active(1) AND public.is_active(true)) AS total FROM public.jobs;

CREATE FUNCTION public.arr_guard(value text[]) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value IS NOT NULL;
CREATE MATERIALIZED VIEW public.array_guarded AS
    SELECT count(*) FILTER (WHERE public.arr_guard(NULL::varchar[])) AS total FROM public.jobs;


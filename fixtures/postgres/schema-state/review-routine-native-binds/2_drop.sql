DROP FUNCTION public.cover_oid_function() CASCADE;
DROP FUNCTION public.cover_boolean(boolean) CASCADE;
DROP TYPE public.cover_body_enum CASCADE;
DROP FUNCTION public.internal_catalog_array(integer[]);
DROP FUNCTION public.modifier_signature(
    time without time zone,
    timestamp with time zone,
    numeric,
    character,
    character varying,
    bit,
    bit varying
);

ANALYZE VERBOSE public.;
ANALYZE VERBOSE public.source_rows (id;
ALTER TABLE public.source_rows ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (SEQUENCE NAME public.explicit_identity_sequence;
ALTER TABLE public.source_rows ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (SEQUENCE NAME public.explicit_identity_sequence INVALID_OPTION);

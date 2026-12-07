CREATE TABLE public.external_type_key (id review_external.mood PRIMARY KEY);
CREATE TABLE public.unaffected_type_key (id integer PRIMARY KEY);
DROP TYPE IF EXISTS review_external.mood CASCADE;

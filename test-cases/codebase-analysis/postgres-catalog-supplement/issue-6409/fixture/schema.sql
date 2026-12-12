CREATE DOMAIN public.label_code AS text;
CREATE TABLE public.samples (
    label public.label_code,
    labels public.label_code[]
);

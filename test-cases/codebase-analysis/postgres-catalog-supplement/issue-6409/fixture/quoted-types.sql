CREATE DOMAIN public."char" AS text;
CREATE DOMAIN public."integer" AS text;
CREATE TABLE public.samples (
    code public."char",
    codes public."char"[],
    label public."integer"
);

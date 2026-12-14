CREATE TABLE public.pigments (id integer PRIMARY KEY);
CREATE TABLE public.mix_template (
  pigment_id integer REFERENCES public.pigments(id),
  details jsonb
);
CREATE TABLE public.mix_04 (pigment_id integer, notes jsonb);
CREATE TABLE public.shade_template (tone integer, details jsonb);

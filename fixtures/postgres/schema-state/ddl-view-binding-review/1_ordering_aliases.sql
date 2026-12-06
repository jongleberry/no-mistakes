CREATE TABLE public.sort_source (id integer PRIMARY KEY, label text);
INSERT INTO public.sort_source VALUES (1, 'z'), (2, 'a'), (3, 'b');
CREATE VIEW public.order_output_renamed (customer, priority) AS
    SELECT id AS original_id, label AS original_label
    FROM public.sort_source ORDER BY (original_label) ASC NULLS LAST, original_id DESC LIMIT 2;
CREATE VIEW public.order_input_unchanged (customer) AS
    SELECT label AS original_label FROM public.sort_source ORDER BY id;
CREATE VIEW public.order_input_shadowed (id) AS
    SELECT label AS original_label FROM public.sort_source ORDER BY id LIMIT 2;
CREATE VIEW public.order_grouped (customer) AS
    SELECT DISTINCT ON (id) id FROM public.sort_source ORDER BY id;

CREATE TABLE public.items (id uuid PRIMARY KEY, root_id uuid REFERENCES public.items(id), name text);
CREATE TABLE public.notes (item_id uuid PRIMARY KEY REFERENCES public.items(id), author_id uuid);
CREATE TABLE public.authors (id uuid PRIMARY KEY);
CREATE TABLE public.tags (item_id uuid REFERENCES public.items(id), root_id uuid);
CREATE TABLE public.events (id uuid PRIMARY KEY, root_id uuid) PARTITION BY RANGE (id);
CREATE TABLE public.pairs (tenant uuid, id uuid, root_id uuid, PRIMARY KEY (tenant, id));
CREATE TABLE public.parents (item_id uuid PRIMARY KEY);
CREATE TABLE public.children () INHERITS (public.parents);
CREATE FUNCTION public.label(value text) RETURNS text LANGUAGE sql AS 'SELECT value';
CREATE FUNCTION public.labels(value text) RETURNS SETOF text LANGUAGE sql AS 'SELECT value';

CREATE VIEW public.v_plain AS SELECT id, root_id FROM public.items;
CREATE VIEW public.v_sub AS SELECT id, root_id, (SELECT 1) AS one FROM public.items;
CREATE VIEW public.v_join AS SELECT i.id, i.root_id FROM public.items i JOIN public.notes n ON n.item_id = i.id;
CREATE VIEW public.v_left AS SELECT i.id, i.root_id FROM public.items i LEFT JOIN public.notes n ON n.item_id = i.id;
CREATE VIEW public.v_join_column AS SELECT i.id, i.root_id, n.item_id AS note FROM public.items i JOIN public.notes n ON n.item_id = i.id;
CREATE VIEW public.v_left_column AS SELECT i.id, i.root_id, n.item_id AS note FROM public.items i LEFT JOIN public.notes n ON n.item_id = i.id;
CREATE VIEW public.v_partitioned AS SELECT e.id, e.root_id, n.item_id AS note FROM public.events e LEFT JOIN public.notes n ON n.item_id = e.id;
CREATE VIEW public.v_computed AS SELECT id, root_id, pg_catalog.lower(name) AS lowered FROM public.items;
CREATE VIEW public.v_chain AS SELECT i.id, i.root_id, a.id AS author FROM public.items i JOIN public.notes n ON n.item_id = i.id JOIN public.authors a ON a.id = n.author_id;
CREATE VIEW public.v_composite AS SELECT tenant, id, root_id, (SELECT 1) AS one FROM public.pairs;

CREATE VIEW public.v_many AS SELECT i.id, i.root_id FROM public.items i JOIN public.tags t ON t.item_id = i.id;
CREATE VIEW public.v_unnest AS SELECT id, root_id, pg_catalog.unnest(ARRAY[1, 2]) AS n FROM public.items;
CREATE VIEW public.v_set_function AS SELECT id, root_id, public.labels(name) AS n FROM public.items;
CREATE VIEW public.v_unknown AS SELECT id, root_id, mystery(name) AS n FROM public.items;
CREATE VIEW public.v_aggregate AS SELECT pg_catalog.max(id::text)::uuid AS id, pg_catalog.max(root_id::text)::uuid AS root_id FROM public.items;
CREATE VIEW public.v_cross AS SELECT i.id, i.root_id FROM public.items i CROSS JOIN public.notes n;
CREATE VIEW public.v_or AS SELECT i.id, i.root_id FROM public.items i JOIN public.notes n ON n.item_id = i.id OR n.item_id = i.root_id;
CREATE VIEW public.v_inherited AS SELECT i.id, i.root_id FROM public.items i JOIN public.parents p ON p.item_id = i.id;

CREATE TABLE public.slugs (code text PRIMARY KEY CHECK (code = lower(code)), root_id uuid REFERENCES public.items(id));
CREATE TABLE public.slug_notes (code text PRIMARY KEY REFERENCES public.slugs(code));
CREATE VIEW public.v_slug_join AS SELECT s.code AS key, s.root_id FROM public.slugs s JOIN public.slug_notes n ON n.code = s.code;
CREATE VIEW public.v_self_join_unaliased AS SELECT items.id, items.root_id FROM public.items JOIN public.items children ON children.root_id = items.id AND items.id = '00000000-0000-0000-0000-000000000001';
CREATE VIEW public.v_self_join_aliased_base AS SELECT items.id, items.root_id FROM public.items children LEFT JOIN public.items ON items.id = children.root_id;
CREATE VIEW public.v_self_join_aliased_base_key AS SELECT children.id, children.root_id FROM public.items children LEFT JOIN public.items ON items.id = children.root_id;

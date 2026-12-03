CREATE TABLE public.expression_tree (id integer, email text) PARTITION BY RANGE (id);
CREATE TABLE public.expression_leaf PARTITION OF public.expression_tree FOR VALUES FROM (0) TO (10);
CREATE UNIQUE INDEX leaf_expression_idx ON public.expression_leaf (id, pg_catalog.lower(email));
CREATE UNIQUE INDEX tree_expression_idx ON public.expression_tree (id, lower(email));

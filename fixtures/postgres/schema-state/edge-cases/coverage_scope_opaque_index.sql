CREATE SCHEMA index_scope;
CREATE TABLE public.index_owner (id integer);
CREATE TABLE index_scope.index_owner (id integer);
CREATE INDEX opaque_index ON public.index_owner (id);
CREATE INDEX opaque_index ON index_scope.index_owner (id);
SET search_path TO index_scope, public;

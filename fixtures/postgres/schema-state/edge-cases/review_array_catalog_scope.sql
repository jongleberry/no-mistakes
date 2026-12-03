-- Substitute the current database name for test_catalog during a live comparison.
CREATE SCHEMA other_array_scope;
CREATE TYPE public.scope_state AS ENUM ('dropped');
CREATE TYPE other_array_scope.scope_state AS ENUM ('retained');
CREATE TABLE public.qualified_array_other_scope (label other_array_scope._scope_state PRIMARY KEY);
CREATE TABLE public.catalog_array_other_scope (label test_catalog.other_array_scope._scope_state PRIMARY KEY);
DROP TYPE IF EXISTS public.untracked_optional_type CASCADE;
DROP TYPE public.scope_state CASCADE;

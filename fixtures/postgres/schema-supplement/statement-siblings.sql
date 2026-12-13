CREATE TABLE public.added (seed integer);
ALTER TABLE public.added ADD COLUMN first_id item_key, ADD second_id "item_key";
CREATE TABLE public.retyped (first_id integer, second_id integer);
ALTER TABLE public.retyped ALTER COLUMN first_id TYPE item_key,
    ALTER second_id SET DATA TYPE item_key;
CREATE TABLE public.aliases (owner_ids item_key[], payer_ids item_key ARRAY);
CREATE TABLE public.seeds (first_id item_key);
CREATE TABLE public.copied (LIKE public.seeds, second_id item_key);
CREATE TABLE public.distinct_names (first_id item_key, second_id "Item_Key");
CREATE TABLE public.renamed (first_id item_key, old_id item_key);
ALTER TABLE public.renamed RENAME COLUMN old_id TO second_id;
CREATE TABLE public.generated (first_id _item_key, second_id "_item_key");
CREATE TYPE public.item_phase AS ENUM ('early', 'late');
SET search_path TO audit, public;
CREATE TABLE public.phases (first_id item_phase, second_id item_phase);
CREATE TABLE public.builtin_change (first_id integer, second_id integer);
SET search_path TO audit, pg_catalog, public;
ALTER TABLE public.builtin_change ALTER COLUMN first_id TYPE _int4,
    ALTER COLUMN second_id TYPE _int4;
CREATE TABLE public.builtin_match (first_id _int4, second_id _int4);
CREATE TABLE public.builtin_flags (first_id _bool, second_id "_bool");
CREATE TABLE public.collision (first_id __int4, second_id __int4);
CREATE TABLE public.suffixed (first_id _bool_1, second_id _bool_1);
SET search_path TO tenant, pg_catalog, audit, public;
CREATE TABLE public.late_owner (first_id _int4, second_id _int4);
CREATE TABLE public.late_flag (first_id _bool, second_id _bool);
CREATE TABLE public.legacy (
    value_1 _int4multirange,
    value_2 _int8multirange,
    value_3 _datemultirange,
    value_4 _nummultirange,
    value_5 _tsmultirange,
    value_6 _tstzmultirange,
    value_7 _pg_snapshot,
    value_8 _regcollation,
    value_9 _xid8,
    value_10 _pg_attribute,
    value_11 _pg_class,
    value_12 _pg_proc,
    value_13 _pg_type
);
CREATE TABLE public.witness (first_id _xid8, second_id _xid8, proof pg_catalog._xid8);
CREATE TABLE public.brackets (first_id _pg_snapshot, second_id _pg_snapshot, proof pg_catalog.pg_snapshot[]);
CREATE TABLE public.quoted (first_id _regcollation, second_id _regcollation, proof "pg_catalog"."_regcollation");
CREATE TABLE public.scalar_proof (first_id _xid8, second_id _xid8, proof pg_catalog.xid8);
CREATE TABLE public.upgraded (first_id _xid8, second_id _xid8);
ALTER TABLE public.upgraded ADD COLUMN proof pg_catalog.xid8;
CREATE TABLE public.changed_proof (first_id _xid8, second_id _xid8, proof integer);
ALTER TABLE public.changed_proof ALTER COLUMN proof SET DATA TYPE pg_catalog.xid8;
CREATE TABLE public.together (first_id integer, second_id integer, proof integer);
ALTER TABLE public.together ALTER first_id TYPE _xid8, ALTER second_id TYPE _xid8,
    ALTER proof TYPE pg_catalog.xid8;
CREATE VIEW public.projected AS SELECT first_id, second_id FROM public.renamed;
CREATE TABLE public.view_copy (LIKE public.projected);
CREATE VIEW public.layered AS
    WITH keys AS (SELECT p.first_id AS a, p.second_id AS b FROM public.projected AS p)
    SELECT k.a AS first_id, k.b AS second_id, 1 AS revision FROM keys AS k;
CREATE TABLE public.view_chain (LIKE public.layered);
CREATE VIEW public.independent AS SELECT first_id, second_id FROM public.copied;
CREATE TABLE public.view_split (LIKE public.independent);
DROP VIEW public.independent;
DROP VIEW public.layered;
DROP VIEW public.projected;

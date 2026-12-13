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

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

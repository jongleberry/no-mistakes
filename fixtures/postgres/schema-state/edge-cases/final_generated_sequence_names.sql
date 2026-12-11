CREATE SCHEMA staging;
CREATE TABLE public.serial_items_01 (id serial);
CREATE TABLE public.serial_items_02 (id serial);
CREATE TABLE public.serial_items_03 (id serial);
CREATE TABLE public.serial_items_04 (id serial);
CREATE TABLE public.serial_items_05 (id serial);
CREATE TABLE public.serial_items_06 (id serial);
CREATE TABLE public.serial_items_07 (id serial);
CREATE TABLE public.serial_items_08 (id serial);
CREATE TABLE public.serial_items_09 (id serial);
CREATE TABLE public.serial_items_10 (id serial);
CREATE TABLE public.serial_items_11 (id serial);
CREATE TABLE public.serial_items_12 (id serial);
CREATE TABLE public.serial_items_13 (id serial);
CREATE TABLE public.serial_items_14 (id serial);
CREATE TABLE public.serial_items_15 (id serial);
CREATE TABLE public.serial_items_16 (id serial);
CREATE TABLE public.serial_items_17 (id serial);
CREATE TABLE public.serial_items_18 (id serial);
CREATE TABLE public.serial_items_19 (id serial);
CREATE TABLE public.serial_items_20 (id serial);
CREATE TABLE public.serial_items_21 (id serial);
CREATE TABLE public.serial_items_22 (id serial);
CREATE TABLE public.serial_items_23 (id serial);
CREATE TABLE public.serial_items_24 (id serial);
CREATE TABLE public.serial_items_25 (id serial);
CREATE TABLE public.serial_items_26 (id serial);
CREATE TABLE public.serial_items_27 (id serial);
CREATE TABLE public.serial_items_28 (id serial);
CREATE TABLE public.serial_items_29 (id serial);
CREATE TABLE public.serial_items_30 (id serial);
CREATE TABLE public.serial_items_31 (id serial);
CREATE TABLE public.serial_items_32 (id serial);
BEGIN;
DO $$ BEGIN
  IF current_setting('migration.create_optional_table', true) = 'on' THEN
    CREATE TABLE public.optional_items (id integer);
  END IF;
END $$;
CREATE TABLE public.rolled_back_items (id serial);
ROLLBACK;

BEGIN;
SAVEPOINT before_optional_items;
DO $$ BEGIN
  IF current_setting('migration.create_optional_table', true) = 'on' THEN
    CREATE TABLE public.optional_items (id integer);
  END IF;
END $$;
CREATE TABLE public.savepoint_items (id serial);
ROLLBACK TO SAVEPOINT before_optional_items;
COMMIT;

DO $$ BEGIN
  IF current_setting('migration.create_optional_table', true) = 'on' THEN
    CREATE TABLE staging.optional_items (id integer);
  END IF;
END $$;
CREATE TABLE staging.first_items (id serial);
DROP TABLE staging.optional_items;
CREATE TABLE staging.second_items (id serial);
DROP SEQUENCE staging.first_items_id_seq CASCADE;

CREATE TABLE public.ddl_target (id integer PRIMARY KEY, value text, CHECK (id >= 0));
CREATE TABLE public.ddl_observer (id integer PRIMARY KEY);
CREATE INDEX ddl_value_idx ON public.ddl_target (value);
CREATE TABLE public.ddl_partitioned (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.ddl_partition PARTITION OF public.ddl_partitioned FOR VALUES FROM (0) TO (10);
CREATE INDEX ddl_partitioned_idx ON ONLY public.ddl_partitioned (id);
CREATE INDEX ddl_leaf_idx ON public.ddl_partition (id);

DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'ALTER TABLE public.ddl_target ALTER COLUMN value TYPE varchar(80)';
    EXECUTE 'ALTER TABLE public.ddl_target ALTER COLUMN value SET DEFAULT ''draft''';
    EXECUTE 'ALTER TABLE public.ddl_target ALTER COLUMN value SET NOT NULL';
    EXECUTE 'ALTER TABLE public.ddl_target ADD CONSTRAINT valid_id CHECK (id < 100) NOT VALID';
    EXECUTE 'ALTER TABLE public.ddl_target VALIDATE CONSTRAINT valid_id';
    EXECUTE 'CREATE INDEX ddl_second_value_idx ON public.ddl_target (value)';
    EXECUTE 'ALTER INDEX public.ddl_value_idx RENAME TO ddl_renamed_value_idx';
    EXECUTE 'COMMENT ON TABLE public.ddl_target IS ''conditional comment''';
    EXECUTE 'ALTER INDEX public.ddl_partitioned_idx ATTACH PARTITION public.ddl_leaf_idx';
    EXECUTE 'DROP TABLE public.ddl_target RESTRICT';
  END IF;
END
$$;

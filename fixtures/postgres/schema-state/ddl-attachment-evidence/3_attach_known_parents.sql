ALTER INDEX missing_child_parent_idx ATTACH PARTITION external_child_idx;
ALTER INDEX repeated_parent_idx ATTACH PARTITION repeated_child_idx;
ALTER INDEX repeated_parent_idx ATTACH PARTITION repeated_child_idx;

DO $conditional$
BEGIN
  IF current_setting('schema_fixture.attach_index', true) = 'on' THEN
    EXECUTE 'ALTER INDEX conditional_parent_idx ATTACH PARTITION conditional_child_idx';
  END IF;
END
$conditional$;

CREATE TABLE restricted_rows (id bigint);
CREATE TABLE unrelated_rows (id bigint);

DO $$
BEGIN
  IF current_setting('app.feature_enabled', true) = 'on' THEN
    EXECUTE 'CREATE POLICY conditional_read ON restricted_rows FOR SELECT USING (true)';
  END IF;
END
$$;

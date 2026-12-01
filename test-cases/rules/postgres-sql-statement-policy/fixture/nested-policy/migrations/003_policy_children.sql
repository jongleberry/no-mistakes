CREATE PROCEDURE cleanup_widgets() LANGUAGE SQL
BEGIN ATOMIC
  DROP TABLE widgets;
  SELECT (((((((((((1)))))))))));
  TRUNCATE archive;
  TRUNCATE staging;
  COMMIT;
  COMMIT;
  ROLLBACK;
  ROLLBACK;
END;

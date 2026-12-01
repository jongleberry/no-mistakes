CREATE PROCEDURE deeply_wrapped_work()
LANGUAGE SQL
BEGIN ATOMIC
  SELECT ((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((1)))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))) end;
  TRUNCATE work_items;
  TRUNCATE work_history;
END;

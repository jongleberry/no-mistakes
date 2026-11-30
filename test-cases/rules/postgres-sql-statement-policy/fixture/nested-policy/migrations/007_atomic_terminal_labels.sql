CREATE PROCEDURE clear_work_tables()
LANGUAGE SQL
BEGIN ATOMIC
  SELECT 1 case;
  SELECT 1 end;
  TRUNCATE work_items;
  TRUNCATE work_history;
END;

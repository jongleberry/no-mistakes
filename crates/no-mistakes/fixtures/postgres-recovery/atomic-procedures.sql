CREATE PROCEDURE add_order(order_id int) LANGUAGE sql BEGIN ATOMIC
  INSERT INTO orders VALUES (order_id);
END;
CREATE OR REPLACE PROCEDURE billing.close_order(order_id int, INOUT note text DEFAULT 'done')
  LANGUAGE sql
  SECURITY DEFINER
  SET search_path = billing, pg_temp
BEGIN ATOMIC
  UPDATE orders SET state = CASE WHEN order_id > 0 THEN 'closed' ELSE 'open' END;
  DELETE FROM carts WHERE id = order_id;
END;
create or replace procedure purge_carts() security invoker set statement_timeout to 1000 language sql begin atomic
  delete from carts;
end;
CREATE PROCEDURE touch_nothing() LANGUAGE sql BEGIN ATOMIC END;
CREATE PROCEDURE no_language() BEGIN ATOMIC
  SELECT 1;
END;
CREATE FUNCTION count_orders() RETURNS bigint LANGUAGE sql SECURITY INVOKER BEGIN ATOMIC
  SELECT count(*) FROM orders;
END;
BEGIN;
DELETE FROM carts;
END;

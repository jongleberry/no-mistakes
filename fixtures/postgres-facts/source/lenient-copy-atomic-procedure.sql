COPY orders (id) FROM stdin;
1
\.
CREATE PROCEDURE add_order(order_id int) LANGUAGE sql BEGIN ATOMIC
  INSERT INTO orders VALUES (order_id);
  DELETE FROM carts;
END;
SELECT 1;
COPY orders (id) FROM stdin;
\.
-- Reload the carts too.
CREATE OR REPLACE PROCEDURE purge_carts() LANGUAGE sql BEGIN ATOMIC
  INSERT INTO carts VALUES (1);
  DELETE FROM carts;
END;
SELECT 2;
COPY orders (id) FROM stdin;
\.
CREATE FUNCTION count_orders() RETURNS bigint LANGUAGE sql BEGIN ATOMIC
  SELECT count(*) FROM orders;
END;
SELECT 3;

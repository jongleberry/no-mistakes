COPY orders (id) FROM stdin;
1
\.
CREATE PROCEDURE add_order(order_id int) LANGUAGE sql BEGIN ATOMIC
  INSERT INTO orders VALUES (order_id);
END;
SELECT 1;
COPY orders (id) FROM stdin;
\.
-- Reload the carts too.
CREATE OR REPLACE PROCEDURE purge_carts() LANGUAGE sql BEGIN ATOMIC
  INSERT INTO carts VALUES (1);
END;
SELECT 2;

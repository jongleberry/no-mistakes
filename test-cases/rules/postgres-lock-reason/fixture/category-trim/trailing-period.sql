-- lock-reason: prevents: lock inversion; writer: rename; category: order.
SELECT * FROM children FOR UPDATE;
-- lock-reason: prevents: slow response; writer: checkout; category: ux.
SELECT * FROM carts FOR UPDATE;

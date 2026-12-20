-- lock-reason: prevents: lock inversion; writer: rename; category: (order)
SELECT * FROM invoices FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: "order"
SELECT * FROM payments FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: | order |
SELECT * FROM refunds FOR UPDATE;

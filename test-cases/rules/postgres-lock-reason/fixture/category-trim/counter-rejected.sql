-- lock-reason: prevents: lock inversion; writer: rename; category: order-only
SELECT * FROM shipments FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: order | extra note
SELECT * FROM dispatches FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: order/ux
SELECT * FROM manifests FOR UPDATE;
-- lock-reason: prevents: slow response; writer: checkout; category: ux-hint
SELECT * FROM previews FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: _order_
SELECT * FROM ledgers FOR UPDATE;

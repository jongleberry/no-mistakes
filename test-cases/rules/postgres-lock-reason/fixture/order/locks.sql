-- lock-reason: prevents: deadlock with fn_project; writer: updateParent; category: order; other: fn_project
SELECT * FROM parents FOR UPDATE;
-- lock-reason: prevents: lock inversion; writer: rename; category: order
SELECT * FROM children FOR UPDATE;
-- lock-reason: category: order; other: ; prevents: wait; writer: purge
SELECT * FROM accounts FOR UPDATE;
-- lock-reason: prevents: slow response; writer: checkout; category: ux
SELECT * FROM carts FOR UPDATE;

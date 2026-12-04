SELECT o.id FROM orders AS o(id, tenant) CROSS JOIN id_view AS v(account_id) WHERE account_id = 42;
SELECT o.id FROM orders AS o CROSS JOIN account_view AS v(view_id, view_account) WHERE account_id = 42;
SELECT o.id FROM orders AS o(id, tenant) CROSS JOIN id_view AS v(account_id) WHERE tenant = 42;
SELECT o.id FROM orders AS o(id, tenant) CROSS JOIN id_view AS v(account_id) WHERE o.tenant = 42;
SELECT g.order_id FROM (orders CROSS JOIN id_view) AS g(order_id, tenant, status, account_id) WHERE account_id = 42;

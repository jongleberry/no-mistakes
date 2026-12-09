SELECT e.tenant
FROM events AS e(event_id, tenant)
CROSS JOIN (SELECT 1 AS account_id) AS d
WHERE account_id = 42;

SELECT e.tenant
FROM events AS e(event_id, tenant)
CROSS JOIN other AS o(account_id)
WHERE account_id = 42;

SELECT e.tenant
FROM events AS e(event_id, tenant)
CROSS JOIN (SELECT * FROM source) AS d
WHERE account_id = 42;

SELECT e.tenant
FROM events AS e(event_id, tenant)
CROSS JOIN (SELECT 1 AS account_id) AS d
CROSS JOIN (SELECT 2 AS account_id) AS d2
WHERE account_id = 42;

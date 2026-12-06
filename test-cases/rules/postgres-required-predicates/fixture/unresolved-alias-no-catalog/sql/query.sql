SELECT e.account_id
FROM events AS e(event_id)
WHERE e.account_id = $1;

SELECT e.status
FROM events AS e(event_id)
WHERE e.status = 'open';

SELECT e.event_id
FROM events AS e(event_id)
WHERE e.event_id = $1;

SELECT e.account_id
FROM events AS e(event_id);

SELECT e.account_id
FROM events AS e(event_id)
CROSS JOIN (SELECT 1 AS marker) AS d
WHERE account_id = 42 AND e.status = 'open';

SELECT e.account_id
FROM events AS e(event_id)
CROSS JOIN (SELECT 1 AS marker) AS d
WHERE e.status = 'open';

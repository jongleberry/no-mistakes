SELECT e.account_id
FROM events AS e(event_id)
WHERE e.account_id = $1;

SELECT e.account_id
FROM events AS e(event_id);

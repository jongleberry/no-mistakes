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

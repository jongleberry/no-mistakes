DELETE FROM entries WHERE id IN (
  SELECT candidate_id
  FROM (reservations r JOIN flags f ON candidate_id = f.flag) AS paired
  LIMIT 1
);

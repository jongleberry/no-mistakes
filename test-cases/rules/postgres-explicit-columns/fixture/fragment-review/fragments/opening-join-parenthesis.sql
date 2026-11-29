SELECT 1 FROM
  ((entries e JOIN narrow_tags t ON (1, '') IN (SELECT e.*)) j
   JOIN narrow_tags t2 ON true) k
WHERE true AND

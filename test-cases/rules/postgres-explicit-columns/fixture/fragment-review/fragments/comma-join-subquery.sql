SELECT 1
FROM narrow_tags z,
     (entries e JOIN narrow_tags t ON (1, '') IN (SELECT e.*)) j
WHERE true AND

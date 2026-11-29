SELECT 1
FROM entries AS preceding, generate_series((SELECT preceding.*), 2) AS series
WHERE

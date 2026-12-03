SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN (
    unknown_peer n
    CROSS JOIN LATERAL (SELECT v.id AS k) q
) d;

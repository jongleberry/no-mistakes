SELECT d.lookup
FROM mystery() p NATURAL FULL JOIN view_people v(id, k)
CROSS JOIN LATERAL (SELECT k AS lookup) d;

SELECT d.lookup
FROM view_people v(id, k) NATURAL FULL JOIN (notes n CROSS JOIN mystery() f) p(other_id)
CROSS JOIN LATERAL (SELECT k AS lookup) d;

SELECT d.lookup
FROM view_people v(id, k) NATURAL FULL JOIN notes p
CROSS JOIN LATERAL (SELECT k AS lookup) d;

SELECT d.lookup
FROM view_people v,
     notes n NATURAL LEFT JOIN LATERAL (SELECT v.id AS k) r
     CROSS JOIN LATERAL (SELECT k AS lookup) d;

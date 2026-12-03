SELECT d.lookup
FROM view_people v(id, k)
NATURAL FULL JOIN catalog_one
CROSS JOIN LATERAL (SELECT k AS lookup) d;

SELECT d.lookup
FROM view_people v(id, k)
NATURAL FULL JOIN catalog_one
NATURAL FULL JOIN catalog_two
NATURAL FULL JOIN catalog_three
NATURAL FULL JOIN catalog_four
NATURAL FULL JOIN catalog_five
NATURAL FULL JOIN catalog_six
NATURAL FULL JOIN catalog_seven
NATURAL FULL JOIN catalog_eight
NATURAL FULL JOIN catalog_nine
CROSS JOIN LATERAL (SELECT k AS lookup) d;

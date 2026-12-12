SELECT label FROM public.parcels_north;
SELECT child.label
FROM public.parcels AS parent
JOIN public.parcels_north AS child ON child.region = parent.related_region
WHERE parent.region = $1;
INSERT INTO public.parcels_north (region, related_region, details)
VALUES (1, $1, jsonb_build_object('relatedId', $1));
INSERT INTO public.parcels_north (region, details)
VALUES (2, jsonb_build_object('relatedId', $1));
SELECT booking.id FROM public.reservations AS booking
WHERE booking.id IN (SELECT candidate_id + 0 FROM public.parcels WHERE region = $1);
SELECT booking.id FROM public.reservations AS booking
WHERE booking.id IN (SELECT related_region + 0 FROM public.parcels WHERE region = $1);
SELECT booking.id FROM public.reservations AS booking
WHERE booking.id IN (
  SELECT candidate_id + 0
  FROM public.parcels CROSS JOIN public.reservations AS local_booking(local_id)
  LIMIT 1
);
SELECT booking.id FROM public.reservations AS booking
WHERE booking.id IN (
  SELECT candidate_id + 0
  FROM public.parcels CROSS JOIN public.reservations AS local_booking(local_id, other_id)
  LIMIT 1
);
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM archive.spaces AS known(id, label) LIMIT 1);
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM archive.spaces AS renamed(space_id, label) LIMIT 1);
SELECT (
  SELECT 1 FROM public.reservations AS renamed(id, other_id)
  CROSS JOIN public.booking_flags AS flags
  WHERE renamed.id = $2 AND flags.flag = 1 AND candidate_id > 0
  UNION ALL
  SELECT 1 FROM public.reservations WHERE id = candidate_id
)
FROM public.reservations AS booking WHERE booking.id = $1;
SELECT (
  SELECT 1 FROM public.reservations AS renamed(id, other_id)
  WHERE id = candidate_id
)
FROM public.reservations AS booking WHERE booking.id = $1;
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM public.booking_labels AS local_view(label) LIMIT 1);
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM public.booking_labels AS local_view(label, other_id) LIMIT 1);

SET search_path TO archive, public;
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM booking_labels AS local_view(label) LIMIT 1);
DELETE FROM public.reservations
WHERE id IN (SELECT id FROM public.booking_labels AS local_view(label) LIMIT 1);
DELETE FROM public.reservations
WHERE id IN (SELECT candidate_id FROM reservations AS local_booking(label) LIMIT 1);
DELETE FROM public.reservations WHERE id IN (
  SELECT paired.candidate_id
  FROM (
    JSON_TABLE((SELECT to_jsonb(id)), '$' COLUMNS (candidate_id int PATH '$')) AS j
    CROSS JOIN (VALUES (1)) AS seed(n)
  ) AS paired CROSS JOIN pg_catalog.abs(1) AS extra
  LIMIT 1
);
DELETE FROM public.reservations WHERE id IN (
  SELECT paired.candidate_id
  FROM (
    JSON_TABLE((SELECT to_jsonb(1)), '$' COLUMNS (candidate_id int PATH '$')) AS j
    CROSS JOIN (VALUES (1)) AS seed(n)
  ) AS paired CROSS JOIN pg_catalog.abs(1) AS extra
  LIMIT 1
);

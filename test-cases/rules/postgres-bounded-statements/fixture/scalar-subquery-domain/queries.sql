-- 1: Clean — boolean domain (2 <= 5) keeps credit despite scalar subquery dependency on allowed ev.
SELECT ff.owner_id, ff.active
FROM external_events ev
JOIN feature_flags ff
  ON ff.owner_id = $1
 AND ff.active = (
   SELECT s.flag
   FROM event_signals s
   WHERE s.event_id = ev.id
   LIMIT 1
 );

-- 2: Reported (wide_buckets, over 10) — integer domain (10 > 5) with unbounded allowed ev.
SELECT wb.owner_id, wb.bucket
FROM external_events ev
JOIN wide_buckets wb
  ON wb.owner_id = $1
 AND wb.bucket = (
   SELECT s.slot
   FROM event_signals s
   WHERE s.event_id = ev.id
   LIMIT 1
 );

-- 3: Clean — bounded outer row (ev.id = $2) proves wide_buckets even though domain 10 > 5.
SELECT wb.owner_id, wb.bucket
FROM external_events ev
JOIN wide_buckets wb
  ON wb.owner_id = $1
 AND wb.bucket = (
   SELECT s.slot
   FROM event_signals s
   WHERE s.event_id = ev.id
   LIMIT 1
 )
WHERE ev.id = $2;

-- 4: Reported (feature_flags) — direct column equality (non-scalar Items pin) does not take domain credit.
SELECT ff.owner_id, ff.active
FROM external_events ev
JOIN feature_flags ff
  ON ff.owner_id = $1
 AND ff.active = ev.is_open;

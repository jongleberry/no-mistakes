-- 1: Reported (channels) — bare column over opaque view is not proven local.
SELECT entry.id, c.title
FROM entries entry
JOIN channels c ON c.slug = (
  SELECT slug
  FROM opaque_channel_view
  WHERE opaque_channel_view.id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 2: Reported (channels) — bare column missing from channel_view resolves to outer c.slug.
SELECT entry.id, c.title
FROM entries entry
JOIN channels c ON c.slug = (
  SELECT slug
  FROM channel_view
  WHERE channel_view.id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 3: Clean — bare column is proven local to channel_refs.
SELECT entry.id, c.title
FROM entries entry
JOIN channels c ON c.slug = (
  SELECT slug
  FROM channel_refs
  WHERE channel_refs.entry_id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 4: Reported (channel_view) — derived-PK view path rejects bare read over opaque view.
SELECT entry.id, v.title
FROM entries entry
JOIN channel_view v ON v.id = (
  SELECT id
  FROM opaque_channel_view
  WHERE opaque_channel_view.id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 5: Clean — derived-PK view path accepts bare read proven local to channel_refs.
SELECT entry.id, v.title
FROM entries entry
JOIN channel_view v ON v.id = (
  SELECT id
  FROM channel_refs
  WHERE channel_refs.entry_id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

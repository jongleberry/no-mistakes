-- 1: Clean — primary-key join on correlated scalar subquery + chained PK join.
SELECT entry.id, primary_channel.title, primary_category.name
FROM entries entry
JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
JOIN categories primary_category ON primary_category.id = primary_channel.category_id
WHERE entry.id = ANY($1::uuid[]);

-- 2: Reported (channels, categories, entry_channels) — key IN (SELECT ...) without a bound.
SELECT entry.id, primary_channel.title, primary_category.name
FROM entries entry
JOIN channels primary_channel ON primary_channel.id IN (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
)
JOIN categories primary_category ON primary_category.id = primary_channel.category_id
WHERE entry.id = ANY($1::uuid[]);

-- 3: Clean — LEFT JOIN on primary key with correlated scalar subquery + chained LEFT JOIN.
SELECT entry.id, primary_channel.title, primary_category.name
FROM entries entry
LEFT JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
LEFT JOIN categories primary_category ON primary_category.id = primary_channel.category_id
WHERE entry.id = ANY($1::uuid[]);

-- 4: Reported (channels) — RIGHT JOIN preserves every row of the keyed table.
SELECT entry.id, primary_channel.title
FROM entries entry
RIGHT JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 5: Reported (channels) — FULL OUTER JOIN preserves both sides.
SELECT entry.id, primary_channel.title
FROM entries entry
FULL OUTER JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 6: Clean — nullable unique key with ordinary equality on LEFT JOIN.
SELECT entry.id, primary_channel.title
FROM entries entry
LEFT JOIN channels primary_channel ON primary_channel.slug = (
  SELECT channels.slug
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 7: Reported (channels) — nullable unique key with IS NOT DISTINCT FROM on LEFT JOIN.
SELECT entry.id, primary_channel.title
FROM entries entry
LEFT JOIN channels primary_channel ON primary_channel.slug IS NOT DISTINCT FROM (
  SELECT channels.slug
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 8: Clean — composite unique key with both columns given.
SELECT entry.id, slot.label
FROM entries entry
JOIN channel_slots slot
  ON slot.tenant_id = entry.tenant_id
 AND slot.channel_id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 9: Reported (channel_slots) — composite unique key with only one column given.
SELECT entry.id, slot.label
FROM entries entry
JOIN channel_slots slot ON slot.channel_id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 10: Reported (entries, channels, categories) — subquery reads an unbounded outer row.
SELECT entry.id, primary_channel.title, primary_category.name
FROM entries entry
JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
JOIN categories primary_category ON primary_category.id = primary_channel.category_id;

-- 11: Reported (channels) — self-correlated scalar subquery.
SELECT primary_channel.id, primary_channel.title
FROM channels primary_channel
WHERE primary_channel.id = (
  SELECT c2.id
  FROM channels c2
  WHERE c2.category_id = primary_channel.category_id
  LIMIT 1
);

-- 12: Clean — derived-PK view joined on correlated scalar subquery.
SELECT entry.id, primary_channel.title
FROM entries entry
JOIN channel_view primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 13: Clean — scalar subquery combined with sibling column in COALESCE.
SELECT entry.id, primary_channel.title
FROM entries entry
JOIN channels primary_channel ON primary_channel.id = COALESCE((
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
), entry.section_id)
WHERE entry.id = ANY($1::uuid[]);

-- 14: Reported (categories, channels) — scalar subquery reads a bounded row and an unbounded row.
SELECT entry.id, primary_channel.title
FROM entries entry
JOIN categories cat ON true
JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
    AND channels.category_id = cat.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 15: Clean — unaliased schema-qualified outer table.
SELECT public.entries.id, primary_channel.title
FROM public.entries
JOIN channels primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = public.entries.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE public.entries.id = ANY($1::uuid[]);

-- 16: Reported (channels) — scalar subquery queries an unknown unaliased inner relation.
SELECT entry.id, primary_channel.title
FROM entries entry
JOIN channels primary_channel ON primary_channel.id = (
  SELECT mystery_links.channel_id
  FROM mystery_links
  WHERE mystery_links.entry_id = entry.id
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

-- 17: Reported (entries, channel_view) — derived-PK view reading an unbounded outer row.
SELECT entry.id, primary_channel.title
FROM entries entry
JOIN channel_view primary_channel ON primary_channel.id = (
  SELECT channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
);

-- 18: Clean — mixes catalog-proven local qualified read public.channels with outer alias entry.
SELECT entry.id, public.channels.title
FROM entries entry
JOIN public.channels ON public.channels.id = (
  SELECT public.channels.id
  FROM entry_channels
  JOIN channels ON channels.id = entry_channels.channel_id
  WHERE entry_channels.entry_id = entry.id
  ORDER BY channels.is_enabled DESC, entry_channels.created_at
  LIMIT 1
)
WHERE entry.id = ANY($1::uuid[]);

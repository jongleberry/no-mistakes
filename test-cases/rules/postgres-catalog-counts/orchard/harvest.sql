SELECT r.tag FROM trellis t
LEFT JOIN grades g ON g.vine = t.tag
LEFT JOIN vines r ON r.tag = COALESCE(t.stock, t.tag)
WHERE t.tag = ANY($1::uuid[]);
SELECT r.tag FROM trellis t
LEFT JOIN grades g ON g.vine = t.tag
LEFT JOIN vines r ON r.stock = COALESCE(t.stock, t.tag)
WHERE t.tag = ANY($1::uuid[]);

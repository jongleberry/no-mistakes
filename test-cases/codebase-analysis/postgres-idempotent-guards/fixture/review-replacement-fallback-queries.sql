SELECT id FROM archive.fallback_parent WHERE id = $1;
SELECT id FROM ONLY archive.fallback_parent WHERE id = $1;
SELECT id FROM archive.shadow_parent WHERE id = $1;
SELECT id FROM archive.readers;

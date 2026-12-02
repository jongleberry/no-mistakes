UPDATE scores SET score = 0 WHERE EXISTS (SELECT 1 FROM (TABLE public.guards) AS g FOR UPDATE OF g);

WITH local_guard AS (SELECT id FROM public.guards)
UPDATE scores SET score = 0 WHERE EXISTS (SELECT 1 FROM (TABLE local_guard) AS g FOR UPDATE OF g);

UPDATE scores SET score = 0 WHERE EXISTS (SELECT 1 FROM (TABLE public.guards) AS g FOR KEY SHARE OF g NOWAIT);

UPDATE scores SET score = 0 WHERE EXISTS (SELECT 1 FROM (TABLE public.guards) AS g FOR UPDATE OF g SKIP LOCKED);

UPDATE scores SET score = 0 WHERE EXISTS (
  SELECT 1 FROM (guards AS g1 CROSS JOIN guards AS g2) AS joined FOR UPDATE
);

UPDATE scores SET score = 0 WHERE EXISTS (
  SELECT 1 FROM (guards AS g1 CROSS JOIN guards AS g2) AS joined, guards AS chosen FOR UPDATE OF chosen
);

SELECT (SELECT i.*) FROM (VALUES (1)) i(score);
SELECT (SELECT i.* FROM (VALUES (2)) i(local_score)) FROM (VALUES (1)) i(score);
SELECT (SELECT i.* FROM view_ids i WHERE i.id = 1) FROM (VALUES (1)) i(score);
SELECT (SELECT (i.*) AS ignored) FROM (VALUES (1)) i(score);

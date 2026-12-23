-- negated AND is OR
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (false AND EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'));
-- double negation over EXISTS
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'));
-- a plain EXISTS
INSERT INTO prompts (body) SELECT 'hi'
WHERE EXISTS (SELECT 1 FROM prompts WHERE body = 'hi');
-- one arm of an OR
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') OR false;
-- the other arm of an OR
INSERT INTO prompts (body) SELECT 'hi'
WHERE true OR NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi');
-- a negated AND of EXISTS and true
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') AND true);
-- both arms of an OR
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') OR NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi');
-- an OR under double negation
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NOT (NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') OR false));
-- a negated OR under double negation
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NOT (true OR EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')));
-- a comparison is not read
INSERT INTO prompts (body) SELECT 'hi'
WHERE EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') = false;
-- IS FALSE is not read
INSERT INTO prompts (body) SELECT 'hi'
WHERE (EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')) IS FALSE;
-- NOT over a function is not read
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT COALESCE(EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'), false);
-- CASE is not read
INSERT INTO prompts (body) SELECT 'hi'
WHERE CASE WHEN EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') THEN false ELSE true END;

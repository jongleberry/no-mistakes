-- direct
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi');
-- three negations
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NOT (NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')));
-- negated OR is AND
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (true OR EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'));
-- negated OR, either order
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') OR false);
-- both negated arms
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (EXISTS (SELECT 1 FROM prompts WHERE body = 'hi') OR EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'));
-- negated AND under negation is AND
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NOT (true AND NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')));
-- conjunct beside an OR
INSERT INTO prompts (body) SELECT 'hi'
WHERE (false OR true) AND NOT (NOT (NOT EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')));
-- parentheses
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT ((EXISTS (SELECT 1 FROM prompts WHERE body = 'hi')));
-- NULL is not true either
INSERT INTO prompts (body) SELECT 'hi'
WHERE NOT (NULL OR EXISTS (SELECT 1 FROM prompts WHERE body = 'hi'));

SELECT E'esc\'\\\nnext', 'it''s
line', "col""name", $1, $plain, 'é',
$tag$
-- lock-reason: prevents: fake; writer: fake
$tag$
FROM jobs FOR UPDATE
;
/* outer
 /* inner */
 lock-reason: prevents: p; writer: w */
SELECT id FROM jobs
;
SELECT $$unterminated
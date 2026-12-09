WITH c AS (
    SELECT (SELECT xmltable.* FROM XMLTABLE(
        '/r' PASSING '<r>1</r>'::xml COLUMNS local_score int PATH '.'
    ))
)
SELECT (SELECT j.* FROM (c a(k) JOIN (VALUES (1)) b(k) USING (k)) j);

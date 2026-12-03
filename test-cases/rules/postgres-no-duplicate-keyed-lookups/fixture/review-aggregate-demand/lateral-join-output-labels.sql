SELECT (
    SELECT j.*
    FROM (
        (VALUES (1)) a(k)
        JOIN LATERAL (SELECT (SELECT a.*)) b USING (k)
    ) j
);

SELECT (
    SELECT j.*
    FROM (
        (VALUES (1)) a(k)
        JOIN (SELECT (SELECT a.*)) b USING (k)
    ) j
);

SELECT (
    SELECT j.*
    FROM (
        (VALUES (1)) p(k)
        JOIN LATERAL (SELECT (SELECT a.*)) b USING (k)
        JOIN (VALUES (1)) a(k) USING (k)
    ) j
);

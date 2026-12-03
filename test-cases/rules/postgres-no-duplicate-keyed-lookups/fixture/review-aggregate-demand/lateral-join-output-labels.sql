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

SELECT (
    SELECT j.*
    FROM (VALUES (1)) i(k)
    CROSS JOIN (
        (VALUES (1)) a(k)
        JOIN LATERAL (SELECT (SELECT i.*)) b USING (k)
    ) j
);

SELECT (
    SELECT j.*
    FROM (
        (VALUES (1)) a(k)
        JOIN LATERAL (SELECT (SELECT i.*)) b USING (k)
    ) j
    CROSS JOIN (VALUES (1)) i(k)
);

SELECT (
    SELECT (SELECT a.*)
    FROM (
        (VALUES (1)) a(k)
        JOIN LATERAL (SELECT (SELECT a.*)) b USING (k)
    ) j
);

WITH RECURSIVE unused AS (SELECT 1)
SELECT (SELECT r9.*)
FROM LATERAL (SELECT s.* FROM supplied s) r0
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r0.*)) a
        JOIN LATERAL (SELECT (SELECT r0.*)) b USING (k)
    ) j
) r1
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r1.*)) a
        JOIN LATERAL (SELECT (SELECT r1.*)) b USING (k)
    ) j
) r2
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r2.*)) a
        JOIN LATERAL (SELECT (SELECT r2.*)) b USING (k)
    ) j
) r3
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r3.*)) a
        JOIN LATERAL (SELECT (SELECT r3.*)) b USING (k)
    ) j
) r4
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r4.*)) a
        JOIN LATERAL (SELECT (SELECT r4.*)) b USING (k)
    ) j
) r5
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r5.*)) a
        JOIN LATERAL (SELECT (SELECT r5.*)) b USING (k)
    ) j
) r6
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r6.*)) a
        JOIN LATERAL (SELECT (SELECT r6.*)) b USING (k)
    ) j
) r7
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r7.*)) a
        JOIN LATERAL (SELECT (SELECT r7.*)) b USING (k)
    ) j
) r8
CROSS JOIN LATERAL (
    SELECT j.*
    FROM (
        LATERAL (SELECT (SELECT r8.*)) a
        JOIN LATERAL (SELECT (SELECT r8.*)) b USING (k)
    ) j
) r9;

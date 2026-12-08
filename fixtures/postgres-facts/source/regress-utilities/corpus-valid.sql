-- PostgreSQL 17 regression witnesses: horology, subselect, and create_role.
EXPLAIN (COSTS OFF) SELECT count(*) FROM date_tbl WHERE f1 BETWEEN SYMMETRIC '1997-01-01' AND '1998-01-01';
DECLARE c1 SCROLL CURSOR FOR SELECT * FROM generate_series(1,4) i WHERE i <> ALL (VALUES (2),(3));
GRANT regress_tenant2 TO regress_createrole WITH INHERIT TRUE, SET FALSE;
GRANT SELECT ON TABLE events TO alice, bob;
REVOKE SELECT ON TABLE events FROM alice RESTRICT;
REINDEX (TABLESPACE fastspace) TABLE events;
CLUSTER (VERBOSE false) events;
VACUUM (BUFFER_USAGE_LIMIT +1.5) events;
SET CONSTRAINTS orders_fk, public.events_fk IMMEDIATE;
SET LOCAL XML OPTION CONTENT;
VACUUM (BUFFER_USAGE_LIMIT -1.5) events;
VACUUM (PARALLEL 0) events;
VACUUM (PARALLEL 1024) events;
REVOKE SELECT ON TABLE events FROM analyst RESTRICT;

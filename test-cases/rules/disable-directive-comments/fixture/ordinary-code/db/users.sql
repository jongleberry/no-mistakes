INSERT INTO paths (root) VALUES ('C:\');
SELECT id FROM users OFFSET 5; -- no-mistakes-disable-line postgres-no-offset: export
SELECT * FROM users WHERE data #>> '{a,b}' = 'x' OFFSET 5; -- no-mistakes-disable-line postgres-no-offset: export
SELECT id FROM users; -- no-mistakes-disable-line postgres-no-offset: no longer needed
SELECT * FROM users WHERE note = '-- no-mistakes-disable-line postgres-no-offset' OFFSET 5;

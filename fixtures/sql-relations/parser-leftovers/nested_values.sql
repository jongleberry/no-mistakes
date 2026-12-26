CREATE VIEW iris_flags AS SELECT true = ANY (VALUES (1 = ANY (VALUES (1), (2))), (false)) AS flag;

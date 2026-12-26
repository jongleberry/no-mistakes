CREATE VIEW iris_broken AS SELECT true = ANY (VALUES (1 = ANY (VALUES (1),)), (false));

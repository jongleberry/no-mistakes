PREPARE typed_lookup (app.prepared_kind) AS SELECT 1;
EXECUTE typed_lookup ('x'::app.executed_kind, (SELECT exec_col FROM exec_rows));

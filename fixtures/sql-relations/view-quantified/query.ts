import { query } from "@example/db";
query(
  "CREATE VIEW iris_rows AS SELECT (x,y) <> ALL (values(1,2),(3,4)) AS c FROM (values(1,2)) v(x,y)",
);
query(
  "CREATE VIEW iris_rows AS SELECT (x,y) <= ANY (values(1,2),(3,4)) AS c FROM (values(1,2)) v(x,y)",
);
query("CREATE VIEW iris_bad AS SELECT x = ANY (VALUES (1),)");

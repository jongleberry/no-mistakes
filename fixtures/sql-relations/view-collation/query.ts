import { query } from "@example/db";
query("CREATE VIEW iris_labels AS SELECT * FROM collation for ('x'::text) c");
query("CREATE VIEW iris_bad AS SELECT * FROM COLLATION FOR (");

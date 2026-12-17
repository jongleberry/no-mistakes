import { query } from "@example/db";

query(
  "/* plan-scenario: example */ SELECT DISTINCT id FROM items GROUP BY DISTINCT ROLLUP (id)",
);

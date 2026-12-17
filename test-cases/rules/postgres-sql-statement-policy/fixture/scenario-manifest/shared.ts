import { query } from "@example/db";

declare const flag: boolean;

query(
  `${flag ? "/* plan-scenario: alpha */" : "/* plan-scenario: beta */"} SELECT DISTINCT id FROM items`,
);

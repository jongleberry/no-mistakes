import { query } from "@example/db";

query("/* plan-scenario: local-plan */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: require-plan */ SELECT DISTINCT id FROM items");

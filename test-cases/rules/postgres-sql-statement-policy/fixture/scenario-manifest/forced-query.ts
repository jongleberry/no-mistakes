import { query } from "@example/db";

query("/* plan-scenario: forced-plan */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: require-plan */ SELECT DISTINCT id FROM items");

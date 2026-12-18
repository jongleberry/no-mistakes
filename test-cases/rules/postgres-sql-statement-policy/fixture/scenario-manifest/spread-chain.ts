import { query } from "@example/db";

query("/* plan-scenario: leaf-a */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: mid-a */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: local-a */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: domain-a */ SELECT DISTINCT id FROM items");

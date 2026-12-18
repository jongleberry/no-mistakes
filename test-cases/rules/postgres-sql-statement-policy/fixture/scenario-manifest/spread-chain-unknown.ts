import { query } from "@example/db";

query("/* plan-scenario: leaf-b */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: leaf-c */ SELECT DISTINCT id FROM items");

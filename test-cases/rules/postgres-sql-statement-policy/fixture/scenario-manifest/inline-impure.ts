import { query } from "@example/db";

query("/* plan-scenario: alpha-tag */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: beta-tag */ SELECT DISTINCT id FROM items");

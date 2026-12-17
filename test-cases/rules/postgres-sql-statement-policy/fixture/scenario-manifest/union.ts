import { query } from "@example/db";

query("/* plan-scenario: alpha */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: beta */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: gamma */ SELECT DISTINCT id FROM items");
query("SELECT DISTINCT name FROM items");
query("SELECT id FROM items");

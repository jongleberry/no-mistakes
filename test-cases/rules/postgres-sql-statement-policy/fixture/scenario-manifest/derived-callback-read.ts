import { query } from "@example/db";

query("/* plan-scenario: feed */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: archive */ SELECT DISTINCT id FROM items");

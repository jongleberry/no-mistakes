import { query } from "@example/db";

query("/* plan-scenario: feed-small */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: feed-large */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: archive-small-offline */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: archive-large-offline */ SELECT DISTINCT id FROM items");

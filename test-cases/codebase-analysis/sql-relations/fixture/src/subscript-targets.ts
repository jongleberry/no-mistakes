import { query, sql } from "@example/db";

query("UPDATE bins SET quantities[1] = feed.n FROM feed WHERE feed.id = bins.id");
query("INSERT INTO bins (quantities[2]) VALUES (3)");
export const tagged = sql`UPDATE warehouse.bins SET quantities[1] = 5;`;
query("UPDATE broken SET quantities[1] =");

import { query } from "@example/db";

export const read = () => query("SELECT * FROM jobs");

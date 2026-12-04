import { query } from "@example/db";

export const summary = () => query(`SELECT * FROM summary`);

import { tables } from "./tables";
import { query } from "@example/db";
query(`SELECT id FROM ${tables.orders}`);

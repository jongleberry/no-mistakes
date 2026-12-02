import { execute } from "@example/db";

declare const columns: string;
execute(`SELECT ${columns} FROM orders`);

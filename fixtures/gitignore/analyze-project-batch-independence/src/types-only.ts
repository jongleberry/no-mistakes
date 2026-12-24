import type { Row } from "./server/db";

export const label = (row: Row) => `row ${row.id}`;

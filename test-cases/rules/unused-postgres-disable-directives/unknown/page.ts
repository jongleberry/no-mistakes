import { query } from "db";
query(`
-- no-mistakes-disable-next-line postgres-no-ofset: legacy page
SELECT id FROM items OFFSET 2
`);

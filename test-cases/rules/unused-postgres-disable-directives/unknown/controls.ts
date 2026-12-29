import { query } from "db";

export const example = `
-- no-mistakes-disable-next-line misspelled-unexecuted
SELECT 1
`;

query(`
SELECT $message$
-- no-mistakes-disable-next-line misspelled-string
$message$
`);

query(`
-- no-mistakes-disable-next-line postgres-no-offset
SELECT id FROM items OFFSET 4
`);

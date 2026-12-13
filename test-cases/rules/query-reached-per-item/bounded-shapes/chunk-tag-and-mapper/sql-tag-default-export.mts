import { SQL as sqlTag } from 'sql-template-strings';

declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

export default { process: exportedAfterInit };

const tag = sqlTag;
void exportedAfterInit(['a']);

async function exportedAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

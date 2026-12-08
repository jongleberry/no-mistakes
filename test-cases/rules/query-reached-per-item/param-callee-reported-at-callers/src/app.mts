type Run = (text: string, params: string[]) => Promise<void>;

declare const pool: { query: Run };
declare function pickRunner(): Run;

async function deleteEach(ids: string[], query: Run) {
  for (const id of ids) {
    await query('DELETE FROM items WHERE id = $1', [id]);
  }
}

export async function viaPool(ids: string[]) {
  await deleteEach(ids, pool.query);
}

export async function viaPicked(ids: string[]) {
  await deleteEach(ids, pickRunner());
}

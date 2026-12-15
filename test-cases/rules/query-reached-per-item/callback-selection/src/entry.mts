import { write } from './db.mjs';
import { handlers } from './handlers.mjs';

type Callback = (id: string) => Promise<void>;
declare function make(): Callback & Record<string, Callback>;

async function clean(_id: string) {}
async function save(id: string) {
  await write(id);
}

async function forEachRow(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[], flag: boolean, other: boolean, key: string) {
  await forEachRow(rows, flag ? make() : save);
  const selected = flag ? make() : save;
  await forEachRow(rows, selected);
  const known = flag ? clean : save;
  await forEachRow(rows, known);
  const nested = flag ? clean : other ? write : clean;
  await forEachRow(rows, nested);

  let replaced = flag ? clean : save;
  replaced = clean;
  await forEachRow(rows, replaced);

  const cleanChoice = flag ? make() : clean;
  await forEachRow(rows, cleanChoice);
  const dynamic = flag ? (save as unknown as Record<string, Callback>)[key] : clean;
  await forEachRow(rows, dynamic);
  const computed = ((flag ? save : clean) as unknown as Record<string, Callback>)[key];
  await forEachRow(rows, computed);
  await forEachRow(rows, flag ? make() : clean);

  await forEachRow(rows, make()[key]);
  const registry = make();
  await forEachRow(rows, registry[key]);
  await forEachRow(rows, flag ? make()[key] : clean);
  const selectedRegistry = flag ? make()[key] : clean;
  await forEachRow(rows, selectedRegistry);

  await forEachRow(rows, handlers.clean);
  await forEachRow(rows, handlers['clean']);
  await forEachRow(rows, handlers.save);
  await forEachRow(rows, handlers[key]);
  await forEachRow(rows, flag ? handlers[key] : clean);
  const selectedHandler = flag ? handlers[key] : clean;
  await forEachRow(rows, selectedHandler);
}

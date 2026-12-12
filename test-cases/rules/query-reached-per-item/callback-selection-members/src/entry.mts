import { write } from './db.mjs';

type Callback = (id: string) => Promise<void>;

async function clean(_id: string) {}
async function save(id: string) {
  await write(id);
}

async function forEachRow(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[], flag: boolean, key: string, override?: Callback) {
  const known = flag ? clean : save;
  const previews = known as unknown as Record<string, Callback>;
  await forEachRow(rows, (known as unknown as Record<string, Callback>)[key]);
  await forEachRow(rows, flag ? previews[key] : save);
  await forEachRow(rows, flag ? (override || save) : clean);
  const fallback = flag ? (override || save) : clean;
  await forEachRow(rows, fallback);
  const mixed = flag ? (previews[key] || save) : clean;
  await forEachRow(rows, mixed);
  const guarded = flag ? (clean || save) : clean;
  await forEachRow(rows, guarded);
  const { preview = clean } = { preview: clean };
  const skipped = flag ? (save && clean) : preview;
  await forEachRow(rows, skipped);
  const awaited = flag ? (await (save as Callback & { preview?: Callback })[key as "preview"]) ?? clean : clean;
  await forEachRow(rows, awaited);
}

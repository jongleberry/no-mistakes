import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async (_id: string) => {};
const clean2 = async (_id: string) => {};
const save = (id: string) => write(id);
declare function make(): Callback;

export async function run(
  rows: string[],
  flag: boolean,
  optional?: Callback,
  promised?: Promise<Callback>,
) {
  await runBatch(rows, flag ? make() : clean);
  const cb1 = flag ? make() : clean;
  await runBatch(rows, cb1);

  await runBatch(rows, flag ? make() : save);
  const cb2 = flag ? make() : save;
  await runBatch(rows, cb2);

  await runBatch(rows, optional ?? make());
  const cb3 = optional ?? make();
  await runBatch(rows, cb3);

  await runBatch(rows, clean ?? make());
  const cb4 = clean ?? make();
  await runBatch(rows, cb4);

  await runBatch(rows, flag || make());
  const cb5 = flag || make();
  await runBatch(rows, cb5);

  await runBatch(rows, flag && make());
  const cb6 = flag && make();
  await runBatch(rows, cb6);

  await runBatch(rows, await (flag ? promised! : clean));
  const cb7 = await (flag ? promised! : clean);
  await runBatch(rows, cb7);

  await runBatch(rows, (flag ? clean : clean2) ?? write);
  const cb8 = (flag ? clean : clean2) ?? write;
  await runBatch(rows, cb8);

  const graphTarget = flag ? clean : save;
  await runBatch(rows, graphTarget);

  let reassigned = flag ? make() : save;
  reassigned = clean;
  await runBatch(rows, reassigned);
}

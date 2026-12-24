import { read } from "@example/db";

const loaders: Record<string, (id: string) => Promise<unknown>> = {};
loaders.item = (id) => read(id);

export async function computedCall(ids: string[], kind: string) {
  for (const id of ids) {
    await loaders[kind](id);
  }
}

export function computedCallback(ids: string[], kind: string) {
  return ids.map(loaders[kind]);
}

export async function control(ids: string[]) {
  for (const id of ids) {
    await read(id);
  }
}

export function notDispatch(rows: string[], level: "log" | "warn", tasks: (() => void)[]) {
  for (let index = 0; index < rows.length; index += 1) {
    rows[index].trim();
    console[level](rows[index]);
    tasks[0]();
  }
}

export function outsideALoop(kind: string) {
  return loaders[kind]("one");
}

export async function suppressed(ids: string[], kind: string) {
  for (const id of ids) {
    // no-mistakes-disable-next-line query-reached-per-item -- bounded repair
    await loaders[kind](id);
  }
}

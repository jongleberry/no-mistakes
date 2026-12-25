import { query, type QueryOptions } from "@example/db";
import { lockItem } from "./items";

type WriteOptions = QueryOptions & {
  notify?: boolean;
  origin?: string;
  expectedId?: string;
  guard?: { assertAllowed(id: string): Promise<void> };
};

const writeDefaults = { notify: false, origin: "local" };

export const exportedDefaults = { ...writeDefaults, expectedId: "1" };

// The settings beside the executor are data: reading them runs no SQL.
export async function lockWithSettings(id: string, options: WriteOptions = {}) {
  if (options?.origin !== "remote" && options.notify === true) return;
  await lockItem(options.expectedId ?? id, options);
}

export async function lockWithDefaults(id: string, options: WriteOptions) {
  const writeOptions = { ...options, ...writeDefaults };
  await lockWithSettings(id, writeOptions);
}

export async function lockWithExportedDefaults(id: string, options: WriteOptions) {
  await lockWithSettings(id, { ...options, ...exportedDefaults });
}

export async function lockWithCopy(id: string, options: WriteOptions) {
  const access = { ...options, notify: false };
  await lockWithSettings(id, access);
}

export async function lockWithInput(input: { id: string; options: WriteOptions }) {
  if (input.options.origin === "remote") return;
  await lockWithSettings(input.id, input.options);
}

export async function lockWithNamedInput({ id, options }: { id: string; options: WriteOptions }) {
  await lockWithSettings(id, options);
}

export async function lockThroughInput(id: string, options: WriteOptions) {
  await lockWithNamedInput({ id, options });
}

export async function lockThroughArrow(id: string, options?: WriteOptions) {
  const execute = (run: any) => run("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  await execute(options?.query ?? query);
}

export async function lockInClosure(id: string, options?: WriteOptions) {
  const run = async () => {
    if (options?.notify !== false) await lockItem(id, { query: options?.query });
  };
  await run();
}

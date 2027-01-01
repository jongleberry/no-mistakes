import { read } from "@data-stores/psql";

export async function visit(first: boolean): Promise<void> {
  if (first) await read();
  await visit(false);
}

export async function ternary(first: boolean): Promise<void> {
  first ? await read() : undefined;
  await ternary(false);
}

export async function conjunction(first: boolean): Promise<void> {
  first && (await read());
  await conjunction(false);
}

export async function disjunction(done: boolean): Promise<void> {
  done || (await read());
  await disjunction(true);
}

export async function coalesce(value?: number): Promise<void> {
  value ?? (await read());
  await coalesce(1);
}

export async function optional(): Promise<void> {
  await read?.();
  await optional();
}

export async function loop(first: boolean): Promise<void> {
  while (first) {
    await read();
    break;
  }
  await loop(false);
}

export async function choice(first: boolean): Promise<void> {
  switch (first) {
    case true:
      await read();
  }
  await choice(false);
}

export async function caught(): Promise<void> {
  try {
    await Promise.resolve();
  } catch {
    await read();
  }
  await caught();
}

export async function tryBody(): Promise<void> {
  try {
    await read();
  } catch {}
  await tryBody();
}

export async function defaultParam(n: number, rows = read()): Promise<void> {
  if (!n) return;
  await defaultParam(n - 1);
}

export async function defaultOnly(rows = read()): Promise<void> {
  await defaultOnly(Promise.resolve(0));
}

export async function defaultBinding(input: { value?: number }): Promise<void> {
  const { value = await read() } = input;
  await defaultBinding({ value });
}

export async function defaultAssignment(input: { value?: number }): Promise<void> {
  let value;
  ({ value = await read() } = input);
  await defaultAssignment({ value });
}

export async function defaultArray(input: number[]): Promise<void> {
  let value;
  [value = await read()] = input;
  await defaultArray([value]);
}

export async function conditionalBeforeExit(first: boolean, stop: boolean): Promise<void> {
  if (first) await read();
  await conditionalBeforeExit(false, false);
  if (stop) return;
}

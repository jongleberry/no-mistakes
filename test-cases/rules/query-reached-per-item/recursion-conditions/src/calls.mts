import { read } from "@data-stores/psql";

export async function assignNullish(cache: { value?: number }): Promise<number> {
  await read();
  cache.value ??= await assignNullish(cache);
  return cache.value;
}

export async function assignOr(cache: { value?: number }): Promise<number> {
  await read();
  cache.value ||= await assignOr(cache);
  return cache.value;
}

export async function assignAnd(cache: { value: number }): Promise<number> {
  await read();
  cache.value &&= await assignAnd(cache);
  return cache.value;
}

export async function destructured(values: number[]): Promise<number> {
  await read();
  const [value = await destructured([1])] = values;
  return value;
}

export function parameter(value: number = parameter(1)): number {
  void read();
  return value;
}

export async function forOf(retry: boolean): Promise<void> {
  for (retry of [true]) {
  }
  if (retry) {
    await read();
    await forOf(false);
  }
}

export async function forIn(retry: string): Promise<void> {
  for (retry in { again: 1 }) {
  }
  if (retry) {
    await read();
    await forIn("");
  }
}

export async function initializer(retry: boolean, unused = (retry = true)): Promise<void> {
  if (retry) {
    await read();
    await initializer(false);
  }
}

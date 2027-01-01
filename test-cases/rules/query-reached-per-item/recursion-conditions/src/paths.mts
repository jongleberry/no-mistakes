import { read } from "@data-stores/psql";

async function guardedRead(first: boolean) {
  if (first) await read();
}

async function helper() {
  await read();
}

export async function conditionalHelper(first: boolean): Promise<void> {
  if (first) await helper();
  await conditionalHelper(false);
}

export async function insideHelper(first: boolean): Promise<void> {
  await guardedRead(first);
  await insideHelper(false);
}

export async function plainHelper(): Promise<void> {
  await helper();
  await plainHelper();
}

export async function mutualA(first: boolean): Promise<void> {
  if (first) await read();
  await mutualB();
}

async function mutualB(): Promise<void> {
  await mutualA(false);
}

export async function finalRead(stop: boolean): Promise<void> {
  if (stop) {
    await read();
    return;
  }
  await finalRead(true);
}

export async function mixed(first: boolean): Promise<void> {
  if (first) await read();
  await helper();
  await mixed(false);
}

export async function arrowDefault(): Promise<void> {
  const next = (rows = read()): Promise<void> => next(rows);
  await next();
}

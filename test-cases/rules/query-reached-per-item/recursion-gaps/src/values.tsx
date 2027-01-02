import { read } from '@data-stores/psql';

export async function argument(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return argument(depth - 1);
}
argument(1);

export async function timer(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return timer(depth - 1);
}
timer(1);

export async function objectValue(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return objectValue(depth - 1);
}
objectValue(1);

export async function arrayValue(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return arrayValue(depth - 1);
}
arrayValue(1);

export async function assigned(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return assigned(depth - 1);
}
assigned(1);

export async function jsxProp(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return jsxProp(depth - 1);
}
jsxProp(1);

export async function failedCaller(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return failedCaller(depth - 1);
}
failedCaller(1);

export async function forwarded(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return forwarded(depth - 1);
}
forwarded(1);

export async function qualified(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return qualified(depth - 1);
}
qualified(1);

export async function onlyExport(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return onlyExport(depth - 1);
}
onlyExport(1);

export async function lostCaller(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return lostCaller(depth - 1);
}
lostCaller(1);

export const pass = (run: any) => run(argument);
export const schedule = (k: number) => setTimeout(timer, 0, k);
export const registry = { objectValue };
export const tasks = [arrayValue];
let handler;
handler = assigned;
export const render = (View: any) => <View onRun={jsxProp} />;
export { onlyExport as publicVisit };

declare function read(...args: any[]): Promise<any>;
declare const config: { chunkSize: number };
const MAX_CHUNK = 500;
const CHUNK = Math.min(config.chunkSize, MAX_CHUNK);
export async function controlMathMinPatchedLater(ids: string[], size: number) {
  const chunk = Math.min(size, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlMathMinConstPatchedLater(ids: string[]) {
  for (let i = 0; i < ids.length; i += CHUNK) await read(ids.slice(i, i + CHUNK));
}
export async function controlMathMinInlinePatchedLater(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}
export function patchMathLater(min: (a: number, b: number) => number) {
  Math.min = min;
}

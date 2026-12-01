declare function read(...args: any[]): Promise<any>;
const MAX_CHUNK = 500;
export function patchMath(min: (a: number, b: number) => number) {
  Math.min = min;
}
export async function controlMathMinPatchedEarlier(ids: string[], size: number) {
  const chunk = Math.min(size, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}

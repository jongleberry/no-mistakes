declare function read(...args: any[]): Promise<any>;
const MAX_CHUNK = 500;
export async function clampedWithShadowedMathWrite(ids: string[], size: number) {
  const chunk = Math.min(size, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export function writeShadowedMath(Math: { min(a: number, b: number): number }) {
  Math.min = (a, b) => a;
}

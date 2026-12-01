declare function read(...args: any[]): Promise<any>;
declare const config: { chunkSize: number };
const MAX_CHUNK = 500;
export async function controlMathMinReplaced(ids: string[], clampToOne: (a: number, b: number) => number) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    Math.min = clampToOne;
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}

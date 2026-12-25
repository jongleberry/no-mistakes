export function makeLoader(): (id: string) => unknown {
  return globalThis.structuredClone;
}

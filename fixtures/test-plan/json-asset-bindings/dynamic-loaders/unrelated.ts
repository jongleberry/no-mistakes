import { createRequire } from 'node:module';

export async function loadUnrelated(name: string) {
  const dynamic = await import(`./${name}`);
  const load = createRequire(import.meta.url);
  return [dynamic, load(name)];
}

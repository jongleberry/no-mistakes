import { load } from './broken';

export async function run(ids: string[]) {
  for (let i = 0; i < ids.length; i += 100) {
    const chunk = ids.slice(i, i + 100);
    await load(chunk);
  }
}

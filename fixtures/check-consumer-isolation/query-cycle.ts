import { load } from './query-broken';
export async function visit(): Promise<void> {
  await load();
  await visit();
}

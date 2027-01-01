import { stepA } from './mutual-a.mts';

export async function stepB(ids: string[], depth: number): Promise<void> {
  if (depth <= 0) return;
  await stepA(ids, depth - 1);
}

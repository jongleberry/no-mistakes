import { LIMITS, readLimit } from './config.mts';

export function nonImported(value: number): number {
  const LIMITS = { pageSize: value };
  const shadowed = LIMITS.pageSize;
  const dynamic = readLimit(LIMITS);
  return shadowed + dynamic;
}

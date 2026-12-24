// Menu du café.
import { LIMITS } from './config.mts';

export function pageSize(value: number): number {
  const maximum = LIMITS.pageSize;
  if (!Number.isInteger(value) || value < 1 || value > maximum) {
    throw new RangeError('out of range');
  }
  return value;
}

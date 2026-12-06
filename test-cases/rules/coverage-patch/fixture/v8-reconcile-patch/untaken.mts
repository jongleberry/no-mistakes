import { LIMITS } from './config.mts';

export function untakenSize(value: number): number {
  if (value < 0) {
    const maximum = LIMITS.pageSize;
    return maximum;
  }
  return value;
}

import { LIMITS } from './config.mts';

export function chained(value: number): number {
  const a = LIMITS.pageSize;
  const b = LIMITS.nested.max;
  return value + a + b;
}

export function shadowedParam(LIMITS: { pageSize: number }): number {
  const m = LIMITS.pageSize;
  return m;
}

export function optionalChain(): number | undefined {
  const m = LIMITS?.pageSize;
  return m;
}

export function beforeHoistedFn(): number {
  const m = LIMITS.pageSize;
  function helper(): number {
    return 1;
  }
  return helper() + m;
}

export function onlyHoistedFnAfter(): void {
  const m = LIMITS.pageSize;
  function helper(): number {
    return m;
  }
}

export function hoistedPositiveUnreachedReturn(): number {
  const m = LIMITS.pageSize;
  function helper(): number {
    return 1;
  }
  return helper() + m;
}

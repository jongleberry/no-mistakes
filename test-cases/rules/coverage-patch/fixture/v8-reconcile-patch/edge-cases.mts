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

export function sharedLineBranch(enabled: boolean): number {
  if (enabled) {
    const m = LIMITS.pageSize;
    return m; } return 0;
}

export function sharedLineContinue(enabled: boolean, fallback: () => number): number {
  if (enabled) {
    const m = LIMITS.pageSize;
    fallback(); } return fallback();
}

export function loopShadows(items: Array<{ pageSize: number }>, obj: Record<string, { pageSize: number }>): number {
  for (const LIMITS of items) {
    const m = LIMITS.pageSize;
    return m;
  }
  for (const LIMITS in obj) {
    const m = (LIMITS as unknown as { pageSize: number }).pageSize;
    return m;
  }
  for (let LIMITS = { pageSize: 1 }; LIMITS.pageSize > 0; ) {
    const m = LIMITS.pageSize;
    return m;
  }
  return 0;
}

export const fnExprShadow = function LIMITS(): number {
  const m = (LIMITS as unknown as { pageSize: number }).pageSize;
  return m;
};

export const arrowAndCatchShadow = (LIMITS: { pageSize: number }): number => {
  const a = LIMITS.pageSize;
  try {
    throw new Error('x');
  } catch (LIMITS) {
    const b = (LIMITS as { pageSize: number }).pageSize;
    return a + b;
  }
};

export function tryBeforeReturn(): number {
  const m = LIMITS.pageSize;
  try {
    return m;
  } catch {
    return 0;
  }
}

export function switchProof(code: number): number {
  const m = LIMITS.pageSize;
  switch (code) { // comment
    case 1:
      return m;
    default:
      return 0;
  }
}

export const topExported = LIMITS.pageSize;
export class IgnoredClassDecl {}
declare namespace IgnoredNs {
  export const x: number;
}
declare const ignoredAmbient: number;
;
const tailNote = topExported; // inline comment
export function reader(): number {
  return tailNote;
}

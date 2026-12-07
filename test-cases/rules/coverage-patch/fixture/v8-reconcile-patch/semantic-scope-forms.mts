import { LIMITS } from './config.mts';

class StaticBlockHoist {
  static {
    {
      var LIMITS = { pageSize: 1 };
    }
    const staticHoisted = LIMITS.pageSize;
    globalThis.staticHoisted = staticHoisted;
  }
}

export function parameterDefaultHoist(enabled = true): number {
  if (enabled) {
    var LIMITS = { pageSize: 2 };
  }
  const parameterDefault = LIMITS.pageSize;
  return parameterDefault;
}

export function labeledHoist(enabled: boolean): number {
  label: {
    if (enabled) {
      var LIMITS = { pageSize: 3 };
    }
  }
  const labeled = LIMITS.pageSize;
  return labeled;
}

export function usingShadow(): number {
  {
    using LIMITS = { pageSize: 4, [Symbol.dispose]() {} };
    const usingScoped = LIMITS.pageSize;
    globalThis.usingScoped = usingScoped;
  }
  return 0;
}

export function unshadowedControl(): number {
  const control = LIMITS.pageSize;
  return control;
}

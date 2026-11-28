export function outerWithCallbacks(items: number[]): number[] {
  function helper(y: number): number {
    return y > 0 ? y : -y;
  }
  if (items.length > 0) {
    return items.filter((x) => x > 1 && x < 10).map(helper);
  }
  return [];
}

export const assignedArrow = (a: boolean, b: boolean): number => (a || b ? 1 : 0);

export const obj = {
  run(x: number): number {
    return x > 0 ? 1 : 0;
  },
  alt: (x: number) => (x && x > 1 ? 1 : 0),
};

export class Service {
  handle(flag: boolean): number {
    if (flag) {
      return 1;
    }
    return 0;
  }

  field = (x: number): number => (x > 0 ? x : 0);
}

export function overloaded(x: string): string;
export function overloaded(x: number): number;
export function overloaded(x: string | number): string | number {
  return typeof x === "string" ? x : String(x);
}

export function leftScope(flag: boolean): number {
  function helper(x: boolean): number {
    return x ? 1 : 0;
  }
  return helper(flag);
}

export function rightScope(flag: boolean): number {
  function helper(x: boolean): number {
    return x ? 2 : 0;
  }
  return helper(flag);
}

export function outerWithComputedMethod(flag: boolean): object {
  class Dynamic {
    [flag ? "a" : "b"](): number {
      return 1;
    }
  }
  return new Dynamic();
}

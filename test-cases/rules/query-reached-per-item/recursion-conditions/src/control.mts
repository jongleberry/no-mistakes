import { read } from "@data-stores/psql";

export async function labelledBreak(first: boolean): Promise<void> {
  walk: {
    if (!first) break walk;
    await read();
    await labelledBreak(false);
  }
}

export async function labelledContinue(skip: boolean): Promise<void> {
  outer: for (const row of [1]) {
    if (skip || !row) continue outer;
    await read();
  }
  await labelledContinue(true);
}

export function* generator(): Generator<number> {
  void read();
  generator();
  yield 1;
}

export async function* asyncGenerator(): AsyncGenerator<number> {
  await read();
  asyncGenerator();
  yield 1;
}

export async function earlyReturn(stop: boolean): Promise<void> {
  try {
    if (stop) return;
  } catch {
    return;
  } finally {
    await Promise.resolve();
  }
  await read();
  await earlyReturn(true);
}

export async function fallthrough(n: number): Promise<void> {
  switch (n) {
    case 1:
      n++;
    case 2:
      await read();
  }
  await fallthrough(0);
}

export async function nested(): Promise<void> {
  function unused() {
    void read();
  }
  await nested();
}

export async function field(): Promise<void> {
  void class {
    value = read();
  };
  await field();
}

export async function staticBlock(skip: boolean): Promise<void> {
  class Local {
    static {
      if (!skip) void read();
    }
  }
  await staticBlock(true);
}

export async function accessorField(): Promise<void> {
  void class {
    accessor value = read();
  };
  await accessorField();
}

export async function staticRead(): Promise<void> {
  class Local {
    static value = read();
  }
  await staticRead();
}

export async function finallyExit(stop: boolean): Promise<void> {
  try {
    await Promise.resolve();
  } finally {
    if (stop) return;
  }
  await read();
  await finallyExit(true);
}

export async function unusedExpression(): Promise<void> {
  void function () {
    void read();
  };
  await unusedExpression();
}

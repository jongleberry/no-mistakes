declare const handlers: Array<(path: string) => void>;
declare const fake: { spawn: (command: string[]) => void };

export class Passed {
  method(exec: (path: string) => void) {
    exec("s/q-parameter.mjs");
  }
  rest(...spawn: Array<(path: string) => void>) {
    fork("s/r-other-name.mjs");
  }
  destructured({ fork }: { fork: (path: string) => void }) {
    fork("s/q-destructured.mjs");
  }
  caught() {
    try {
    } catch (spawn) {
      (spawn as (path: string) => void)("s/q-catch.mjs");
    }
  }
  loop() {
    for (const fork of handlers) fork("s/q-loop.mjs");
  }
}

export const named = function spawn() {
  spawn("s/q-function-name.mjs");
};

export class BunShadows {
  caught() {
    try {
    } catch (Bun) {
      (Bun as typeof fake).spawn(["bun", "s/q-bun-catch.mjs"]);
    }
  }
  loop() {
    for (const Bun of [fake]) Bun.spawn(["bun", "s/q-bun-loop.mjs"]);
  }
  switched(value: number) {
    switch (value) {
      case 1:
        const Bun = fake;
        Bun.spawn(["bun", "s/q-bun-switch.mjs"]);
    }
  }
  static {
    const Bun = fake;
    Bun.spawn(["bun", "s/q-bun-static.mjs"]);
  }
}

export const functionName = function Bun() {
  Bun.spawn(["bun", "s/q-bun-function-name.mjs"]);
};
export const className = class Bun {
  run() {
    Bun.spawn(["bun", "s/q-bun-class-name.mjs"]);
  }
};

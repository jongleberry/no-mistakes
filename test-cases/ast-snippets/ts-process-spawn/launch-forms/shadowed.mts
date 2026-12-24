declare const handlers: Array<(path: string) => void>;
declare const fake: { spawn: (command: string[]) => void };
declare const nodeFork: (path: string) => void;

// Launchers that are passed in: the file they are given is still launched.
export class Passed {
  method(exec: (path: string) => void) {
    exec("s/r-parameter.mjs");
  }
  destructured({ fork }: { fork: (path: string) => void }) {
    fork("s/r-destructured.mjs");
  }
  defaulted(fork = nodeFork) {
    fork("s/r-default-parameter.mjs");
  }
  loop() {
    for (const fork of handlers) fork("s/r-loop.mjs");
  }
}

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

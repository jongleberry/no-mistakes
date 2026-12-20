type FakeBun = { serve: (config: unknown) => unknown };
const fakeBun: FakeBun = { serve: () => ({}) };

function start(Bun: FakeBun) {
  Bun.serve({ routes: { "/api/fake-fn": () => new Response("no") } });
}

const namedExpr = function Bun() {
  (Bun as unknown as FakeBun).serve({
    routes: { "/api/fake-named-expr": () => new Response("no") },
  });
};

const anonExpr = function (Bun: FakeBun) {
  Bun.serve({ routes: { "/api/fake-anon-expr": () => new Response("no") } });
};

const arrow = (Bun: FakeBun) => {
  Bun.serve({ routes: { "/api/fake-arrow": () => new Response("no") } });
};

const nestedArrow = (Bun: FakeBun) => () =>
  Bun.serve({ routes: { "/api/fake-nested-arrow": () => new Response("no") } });

class Server {
  start(Bun: FakeBun) {
    Bun.serve({ routes: { "/api/fake-class-method": () => new Response("no") } });
  }
  run = (Bun: FakeBun) =>
    Bun.serve({ routes: { "/api/fake-field-arrow": () => new Response("no") } });
}

const holder = {
  start(Bun: FakeBun) {
    Bun.serve({ routes: { "/api/fake-obj-method": () => new Response("no") } });
  },
};

function destructured({ Bun }: { Bun: FakeBun }) {
  Bun.serve({ routes: { "/api/fake-destructured": () => new Response("no") } });
}

function arrayParam([Bun]: [FakeBun]) {
  Bun.serve({ routes: { "/api/fake-array": () => new Response("no") } });
}

function defaulted(Bun: FakeBun = fakeBun) {
  Bun.serve({ routes: { "/api/fake-default": () => new Response("no") } });
}

function destructuredDefault({ Bun = fakeBun }: { Bun?: FakeBun } = {}) {
  Bun.serve({ routes: { "/api/fake-destructured-default": () => new Response("no") } });
}

function rested(...Bun: FakeBun[]) {
  (Bun as unknown as FakeBun).serve({
    routes: { "/api/fake-rest": () => new Response("no") },
  });
}

function withGlobal(globalThis: { Bun: FakeBun }) {
  globalThis.Bun.serve({ routes: { "/api/fake-global-param": () => new Response("no") } });
}

try {
  throw fakeBun;
} catch (Bun) {
  (Bun as FakeBun).serve({ routes: { "/api/fake-catch": () => new Response("no") } });
}

try {
  throw { Bun: fakeBun };
} catch ({ Bun }) {
  (Bun as FakeBun).serve({ routes: { "/api/fake-catch-destructured": () => new Response("no") } });
}

try {
  throw { Bun: fakeBun };
} catch (globalThis) {
  (globalThis as { Bun: FakeBun }).Bun.serve({
    routes: { "/api/fake-catch-global": () => new Response("no") },
  });
}

try {
  throw new Error("ignored");
} catch {
  void 0;
}

export {
  anonExpr,
  arrayParam,
  arrow,
  defaulted,
  destructured,
  destructuredDefault,
  holder,
  namedExpr,
  nestedArrow,
  rested,
  Server,
  start,
  withGlobal,
};

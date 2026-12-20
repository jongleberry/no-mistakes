type FakeBun = { serve: (config: unknown) => unknown };
const fakeBun: FakeBun = { serve: () => ({}) };

function shadowedParam(Bun: FakeBun) {
  Bun.serve({ routes: { "/api/fake-param": () => new Response("no") } });
}

const shadowedGlobal = (globalThis: { Bun: FakeBun }) => {
  globalThis.Bun.serve({ routes: { "/api/fake-global-param": () => new Response("no") } });
};

try {
  throw fakeBun;
} catch (Bun) {
  (Bun as FakeBun).serve({ routes: { "/api/fake-catch": () => new Response("no") } });
}

function startServer(config: { port: number }) {
  Bun.serve({
    port: config.port,
    routes: {
      "/api/real-in-fn": () => new Response("ok"),
    },
  });
}

Bun.serve({
  routes: {
    "/api/real-after-shadow": () => new Response("ok"),
  },
});

globalThis.Bun.serve({
  routes: {
    "/api/real-global-after-shadow": () => new Response("ok"),
  },
});

export { shadowedGlobal, shadowedParam, startServer };

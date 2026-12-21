type FakeBun = { serve: (config: unknown) => unknown };
const fakeBun: FakeBun = { serve: () => ({}) };

{
  const Bun = fakeBun;
  Bun.serve({ routes: { "/api/fake-block": () => new Response("no") } });
}

Bun.serve({ routes: { "/api/after-block": () => new Response("ok") } });

for (const Bun of [fakeBun]) {
  Bun.serve({ routes: { "/api/fake-for": () => new Response("no") } });
}

Bun.serve({ routes: { "/api/after-for": () => new Response("ok") } });

{
  class Bun {
    static serve(_config: unknown) {
      return {};
    }
  }
  Bun.serve({ routes: { "/api/fake-class": () => new Response("no") } });
}

Bun.serve({ routes: { "/api/after-class": () => new Response("ok") } });

const localClass = class Bun {
  static serve(_config: unknown) {
    return {};
  }
};

Bun.serve({ routes: { "/api/after-class-expr": () => new Response("ok") } });

function varHoist() {
  {
    var Bun = fakeBun;
  }
  Bun.serve({ routes: { "/api/fake-var-hoist": () => new Response("no") } });
}

export { localClass, varHoist };

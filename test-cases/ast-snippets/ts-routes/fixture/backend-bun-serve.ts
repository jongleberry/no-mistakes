const segment = "orders";
const CONST_PATH = "/api/const-key";
export const EXPORTED_PATH = `/api/exported-key`;
let mutablePath = "/api/mutable-key";
const nonRoute = "api/no-slash";

export default Bun.serve({
  routes: {
    "/api/health": () => new Response("ok"),
    "/api/orders": {
      GET: () => new Response("list"),
      DELETE: false,
    },
    [`/api/ready`]: () => new Response("ready"),
    [CONST_PATH]: () => new Response("const"),
    [EXPORTED_PATH]: () => new Response("exported"),
    [mutablePath]: () => new Response("mutable"),
    [nonRoute]: () => new Response("non-route"),
    ["/api/" + segment]: () => new Response("dynamic"),
    "/api/disabled": false,
  },
});

{
  const BLOCK_PATH = "/api/block-const";
  Bun.serve({
    routes: {
      [BLOCK_PATH]: () => new Response("block"),
    },
  });
}

function shadowedConst(CONST_PATH: string) {
  Bun.serve({
    routes: {
      [CONST_PATH]: () => new Response("shadowed-const"),
    },
  });
}

function shadowedDestructured({ CONST_PATH }: { CONST_PATH: string }) {
  Bun.serve({
    routes: {
      [CONST_PATH]: () => new Response("shadowed-destructured"),
    },
  });
}

function shadowedArrayParam([CONST_PATH]: [string]) {
  Bun.serve({
    routes: {
      [CONST_PATH]: () => new Response("shadowed-array"),
    },
  });
}

function shadowedRestParam(...CONST_PATH: string[]) {
  Bun.serve({
    routes: {
      [CONST_PATH[0]]: () => new Response("shadowed-rest-index"),
      [CONST_PATH]: () => new Response("shadowed-rest"),
    },
  });
}

function shadowedDefaultParam(CONST_PATH = "/api/default-param") {
  Bun.serve({
    routes: {
      [CONST_PATH]: () => new Response("shadowed-default"),
    },
  });
}

{
  const { CONST_PATH } = { CONST_PATH: "/api/destructured-local" };
  Bun.serve({
    routes: {
      [CONST_PATH]: () => new Response("shadowed-local-destructured"),
    },
  });
}

const AFTER_SHADOW = "/api/after-shadow";
function shadowAfter({ AFTER_SHADOW }: { AFTER_SHADOW: string }) {
  Bun.serve({ routes: { [AFTER_SHADOW]: () => new Response("skip") } });
}
Bun.serve({
  routes: {
    [AFTER_SHADOW]: () => new Response("outer-restored"),
  },
});

globalThis.Bun.serve({
  routes: {
    "/api/global": () => new Response("global"),
  },
});

function shadowed() {
  const Bun = { serve: (_cfg: unknown) => ({}) };
  Bun.serve({
    routes: {
      "/api/shadowed": () => new Response("shadowed"),
    },
  });
}

const configRef = {};
const spreadRoutes = {};
Bun.serve(configRef);
Bun.serve({ port: 3000 });
Bun.serve({ routes: { ...spreadRoutes } });
otherServer.serve({ routes: { "/api/other": () => new Response("skip") } });

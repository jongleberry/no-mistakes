const ROUTE_PATH = "/api/outer-const";
let reassignedPath = "/api/reassigned";
let blockReassigned = "/api/block-reassigned";

function loadConfig(): { ROUTE_PATH: string; path: string; blockReassigned: string } {
  return {
    ROUTE_PATH: "/api/from-config",
    path: "/api/from-config",
    blockReassigned: "/api/from-config",
  };
}

function shadowedObjectParam({ ROUTE_PATH }: { ROUTE_PATH: string }) {
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("shadowed-object"),
    },
  });
}

function shadowedArrayParam([ROUTE_PATH]: [string]) {
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("shadowed-array"),
    },
  });
}

function shadowedRestParam(...ROUTE_PATH: string[]) {
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("shadowed-rest"),
    },
  });
}

const shadowedArrowParam = ({ ROUTE_PATH }: { ROUTE_PATH: string }) => {
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("shadowed-arrow"),
    },
  });
};

{
  const { ROUTE_PATH } = loadConfig();
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("shadowed-local-destructured"),
    },
  });
}

{
  const { length: ROUTE_PATH } = "/api/fragment";
  Bun.serve({
    routes: {
      [ROUTE_PATH]: () => new Response("length"),
    },
  });
}

reassignedPath = loadConfig().path;
Bun.serve({
  routes: {
    [reassignedPath]: () => new Response("reassigned"),
  },
});

{
  ({ blockReassigned } = loadConfig());
}
Bun.serve({
  routes: {
    [blockReassigned]: () => new Response("block-reassigned"),
  },
});

Bun.serve({
  routes: {
    [ROUTE_PATH]: () => new Response("outer-restored"),
  },
});

export function startBoundBunServers() {
  const runtime = Bun;
  runtime.serve({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });

  globalThis.Bun.serve({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });

  const { serve } = Bun;
  serve({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });

  const serveFn = Bun.serve;
  serveFn({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });

  {
    const Bun = { serve: (opts: { port: number }) => opts };
    Bun.serve({ port: 0 });
  }
  Bun.serve({ port: 0 });
}

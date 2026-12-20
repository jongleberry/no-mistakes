export function startSafeServers(listenPort: number, other: { serve(opts: { port: number }): void }) {
  Bun.serve({
    port: 3000,
    fetch() {
      return new Response("ok");
    },
  });
  Bun.serve({
    port: listenPort,
    fetch() {
      return new Response("ok");
    },
  });
  Bun.serve({
    fetch() {
      return new Response("ok");
    },
  });
  other.serve({ port: 0 });
}

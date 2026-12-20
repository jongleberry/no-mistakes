export function startServers() {
  Bun.serve({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });
  Bun["serve"]({
    port: 0,
    fetch() {
      return new Response("ok");
    },
  });
  Bun[`serve`]({
    port: +0,
    fetch() {
      return new Response("ok");
    },
  });
}

declare const topic: string;
Bun.serve({
  routes: {
    ["/events/" + topic]: () => new Response("queued"),
  },
});

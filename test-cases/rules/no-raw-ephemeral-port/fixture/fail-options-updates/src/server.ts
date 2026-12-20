export function startWithUpdatedOptions(
  server: { listen(arg: { port: number }): void },
) {
  const fetch = () => new Response("ok");
  const options = { port: 0, fetch };
  Bun.serve(options);

  const listenOptions = { port: 0 };
  server.listen(listenOptions);

  const incremented = { port: 0, fetch };
  incremented.port++;
  Bun.serve(incremented);

  const listenIncremented = { port: 0 };
  listenIncremented.port++;
  server.listen(listenIncremented);
}

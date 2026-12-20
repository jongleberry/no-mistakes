export function startWithOptionsVariables(
  server: { listen(arg: number | { port: number }): void },
) {
  const fetch = () => new Response("ok");
  const options = { port: 0, fetch };
  Bun.serve(options);

  const ephemeralPort = 0;
  Bun.serve({ port: ephemeralPort, fetch });

  const base = { port: 0 };
  Bun.serve({ ...base, fetch });

  const listenOptions = { port: 0 };
  server.listen(listenOptions);
  server.listen(ephemeralPort);
}

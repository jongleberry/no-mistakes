export function startWithUpdatedOptions(
  server: { listen(arg: { port: number }): void },
) {
  const fetch = () => new Response("ok");
  const incremented = { port: 0, fetch };
  incremented.port++;
  Bun.serve(incremented);

  const compound = { port: 0, fetch };
  compound.port += 1;
  Bun.serve(compound);

  const logical = { port: 0, fetch };
  logical.port ||= 3000;
  Bun.serve(logical);

  const listenIncremented = { port: 0 };
  listenIncremented.port++;
  server.listen(listenIncremented);

  const listenCompound = { port: 0 };
  listenCompound["port"] += 1;
  server.listen(listenCompound);

  const listenLogical = { port: 0 };
  listenLogical.port ||= 3000;
  server.listen(listenLogical);
}

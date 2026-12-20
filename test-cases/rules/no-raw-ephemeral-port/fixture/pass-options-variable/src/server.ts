import { overrides } from "./overrides";

export function startWithSafeOptionsVariables(
  server: { listen(arg: number | { port: number }): void },
  externalOptions: { port: number; fetch: () => Response },
) {
  const fetch = () => new Response("ok");
  const safeOptions = { port: 3000, fetch };
  Bun.serve(safeOptions);

  const defaultPortOptions = { fetch };
  Bun.serve(defaultPortOptions);

  let reassigned = { port: 0, fetch };
  reassigned = { port: 3000, fetch };
  Bun.serve(reassigned);

  const mutated = { port: 0, fetch };
  mutated.port = 3000;
  Bun.serve(mutated);

  const base = { port: 0 };
  Bun.serve({ ...base, port: 3000, fetch });

  const overriddenBunOptions = { port: 0, fetch, ...overrides };
  Bun.serve(overriddenBunOptions);
  Bun.serve({ port: 0, fetch, ...overrides });

  Bun.serve(externalOptions);

  const safeListenOptions = { port: 3000 };
  server.listen(safeListenOptions);
  const overriddenListenOptions = { port: 0, ...overrides };
  server.listen(overriddenListenOptions);
  server.listen({ port: 0, ...overrides });
  server.listen(externalOptions);
}

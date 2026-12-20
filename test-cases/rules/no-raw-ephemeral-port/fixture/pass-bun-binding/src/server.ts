export function startShadowedLocal() {
  const Bun = { serve: (opts: { port: number }) => opts };
  Bun.serve({ port: 0 });
  const { serve } = Bun;
  serve({ port: 0 });
}

export function startShadowedParam(Bun: { serve(opts: { port: number }): void }) {
  Bun.serve({ port: 0 });
}

export function startReassignedBun(fallback: { serve(opts: { port: number }): void }) {
  let runtime = Bun;
  runtime = fallback;
  runtime.serve({ port: 0 });
}

export function startShadowedGlobalThis() {
  const globalThis = { Bun: { serve: (opts: { port: number }) => opts } };
  globalThis.Bun.serve({ port: 0 });
}

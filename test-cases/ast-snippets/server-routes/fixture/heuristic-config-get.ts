export function readSettings(
  config: { get: (key: string, opts?: unknown) => unknown },
  cookies: { delete: (name: string, opts?: unknown) => unknown },
  unknownRouter: { get: (...args: unknown[]) => unknown },
  handler: () => void,
) {
  config.get("plain");
  config.get("mail.host", { infer: true });
  config.get("mail.host", { infer: true } as const);
  config.get("mail.port", { infer: true } satisfies Record<string, boolean>);
  config.get("app.port", 3000);
  config.get("app.name", "demo", true, null, 1n, `fallback`);
  cookies.delete("session", { path: "/" });
  unknownRouter.get("/real", () => {});
  unknownRouter.get("/with-opts", { preHandler: true }, handler);
}

export async function plugin(
  app: { get: (...args: unknown[]) => unknown; delete: (...args: unknown[]) => unknown },
  list: () => unknown,
  handler: () => unknown,
  shared: Record<string, unknown>,
  computedKey: string,
) {
  app.get("/a", { handler: list });
  app.get("/b", {
    schema: {},
    handler(_req: unknown) {
      return 1;
    },
  });
  app.delete("/c", { schema: {}, handler });
  app.get("/d", { ...shared });
  app.get("/f", { [computedKey]: list });
  app.get("/g", { handler: list } as Record<string, unknown>);
  app.get("/h", { handler: () => 1 } satisfies Record<string, unknown>);
}

export default async function (app: { get: (...args: unknown[]) => unknown }) {
  app.get("/e", { handler: () => 1 });
}

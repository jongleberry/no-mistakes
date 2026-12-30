export function readSettings(
  config: { get: (key: string, opts?: unknown) => unknown },
  cookies: { delete: (name: string, opts?: unknown) => unknown },
  unknownRouter: { get: (...args: unknown[]) => unknown },
  handler: () => void,
) {
  config.get("plain");
  config.get("mail.host", { infer: true });
  config.get("app.port", 3000);
  config.get("app.name", "demo", true, null, 1n, `fallback`);
  cookies.delete("session", { path: "/" });
  unknownRouter.get("/real", () => {});
  unknownRouter.get("/with-opts", { preHandler: true }, handler);
}

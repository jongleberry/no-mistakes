const PATH = "/api/const";

listen((PATH) => Bun.serve({ routes: { [PATH]: ok } }));
try {
  run();
} catch (PATH) {
  Bun.serve({ routes: { [PATH]: ok } });
}
for (const Bun of servers) Bun.serve({ routes: { "/ignored": ok } });
listen((globalThis) => globalThis.Bun.serve({ routes: { "/ignored-global": ok } }));
try {
  run();
} catch (globalThis) {
  globalThis.Bun.serve({ routes: { "/ignored-caught-global": ok } });
}

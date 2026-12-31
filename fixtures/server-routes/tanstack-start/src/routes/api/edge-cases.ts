import { createFileRoute } from "@tanstack/react-router";

function shadowed() {
  const createFileRoute = (_path: string) => (_opts: object) => ({});
  return createFileRoute("/api/shadowed")({
    server: {
      handlers: {
        GET: async () => new Response("no"),
      },
    },
  });
}

export { shadowed };
export const Route = createFileRoute("/api/dynamic")({
  server: {
    handlers: makeDynamicHandlers(),
  },
});

declare function makeDynamicHandlers(): Record<string, unknown>;

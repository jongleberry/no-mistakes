import { createFileRoute } from "@tanstack/react-router";

declare const importedOpts: object;
declare const importedServer: object;
declare const importedHandlers: Record<string, unknown>;
declare const dynamicMethod: string;

const CONST_METHOD = "DELETE";
const sharedHandlers = {
  GET: async () => new Response("shared"),
};
const constHandlers = {
  ...sharedHandlers,
  [CONST_METHOD]: async () => new Response("deleted"),
};
const constServer = { handlers: constHandlers };
const constRouteOpts = { server: constServer };
const uiOnlyOpts = { component: () => null };
const earlyServer = { handlers: { GET: async () => new Response("early") } };

export const GroupLogin = createFileRoute("/(auth)/api/login")({
  server: { handlers: { POST: async () => new Response("login") } },
});

export const TrailingUnderscore = createFileRoute("/posts_/$postId/export")({
  server: { handlers: { GET: async () => new Response("export") } },
});

export const OptionalLocale = createFileRoute("/{-$locale}/api/items")({
  server: { handlers: { GET: async () => new Response("items") } },
});

export const SuffixParam = createFileRoute("/files/{$name}.json")({
  server: { handlers: { GET: async () => new Response("file") } },
});

export const PrefixParam = createFileRoute("/user-{$id}")({
  server: { handlers: { GET: async () => new Response("user") } },
});

export const EscapedDollar = createFileRoute("/[$]/literal")({
  server: { handlers: { GET: async () => new Response("dollar") } },
});

export const ConstOptsRoute = createFileRoute("/api/const-opts")(constRouteOpts);

// Last-one-wins overrides:
export const OverrideServerRoute = createFileRoute("/api/override-server")({
  server: importedServer,
  server: { handlers: { POST: async () => new Response("winner") } },
});

export const ClearServerRoute = createFileRoute("/api/cleared-server")({
  server: constServer,
  server: undefined,
});

export const OverrideHandlersRoute = createFileRoute("/api/override-handlers")({
  server: {
    ...earlyServer,
    handlers: { PUT: async () => new Response("put-winner") },
  },
});

export const OverrideMethodRoute = createFileRoute("/api/override-method")({
  server: {
    handlers: {
      ...sharedHandlers,
      GET: async () => new Response("get-winner"),
    },
  },
});

// Quiet UI-only and middleware-only routes:
export const UiOnlyRoute = createFileRoute("/ui-only")(uiOnlyOpts);
export const UiConstSpreadRoute = createFileRoute("/ui-const-spread")({
  component: () => null,
  ...uiOnlyOpts,
});
export const MiddlewareOnlyRoute = createFileRoute("/api/middleware-only")({
  server: { middleware: [] },
});

// Warnings for unanalyzable options, spreads, server, and computed key:
export const UiImportedSpreadRoute = createFileRoute("/ui-imported-spread")({
  component: () => null,
  ...importedOpts,
});
export const DynamicOptsRoute = createFileRoute("/api/dyn-opts")(importedOpts);
export const DynamicServerRoute = createFileRoute("/api/dyn-server")({
  server: importedServer,
});
export const SpreadServerRoute = createFileRoute("/api/spread-server")({
  server: { ...importedServer },
});
export const SpreadHandlersRoute = createFileRoute("/api/spread-handlers")({
  server: { handlers: { ...importedHandlers } },
});
export const ComputedKeyRoute = createFileRoute("/api/computed-key")({
  server: { handlers: { [dynamicMethod]: async () => new Response("dyn") } },
});

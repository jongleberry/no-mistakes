import * as Router from "@tanstack/react-router";
import { createServerFileRoute } from "@tanstack/react-start/server";

const STATIC_PATH = "/api/const-path";

export const ConstRoute = Router.createFileRoute(STATIC_PATH)({
  server: {
    handlers: ({ createHandlers }) => {
      return createHandlers({
        GET: async () => new Response("const"),
      });
    },
  },
});

export const FnExprRoute = Router.createFileRoute("/api/fn-expr")({
  server: {
    handlers: function () {
      return {
        POST: async () => new Response("fn"),
      };
    },
  },
});

export const ChainedRoute = createServerFileRoute("/api/chained")
  .middleware([])
  .methods({
    PATCH: async () => new Response("patched"),
  });

export const DynamicPathRoute = Router.createFileRoute(makePath())({
  server: {
    handlers: {
      GET: async () => new Response("dyn"),
    },
  },
});

declare function makePath(): string;

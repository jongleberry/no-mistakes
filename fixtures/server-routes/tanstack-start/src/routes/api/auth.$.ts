import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("auth");

export const Route = createFileRoute("/api/auth/$")({
  server: {
    handlers: ({ createHandlers }) =>
      createHandlers({
        GET: handle,
        POST: handle,
      }),
  },
});

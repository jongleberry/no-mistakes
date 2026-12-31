import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("ok");

export const Route = createFileRoute("/api/health")({
  server: {
    handlers: {
      GET: handle,
      POST: handle,
      OPTIONS: handle,
    },
  },
});

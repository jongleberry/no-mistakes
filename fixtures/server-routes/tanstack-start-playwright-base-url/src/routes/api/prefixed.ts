import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("ok");

export const Route = createFileRoute("/api/prefixed")({
  server: { handlers: { GET: handle } },
});

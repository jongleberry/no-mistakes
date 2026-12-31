import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("ok");

export const Route = createFileRoute("/v1/api/prefixed")({
  server: { handlers: { GET: handle } },
});

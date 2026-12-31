import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("ok");

export const Route = createFileRoute("/v1/api/proto-tpl/$id")({
  server: { handlers: { GET: handle } },
});

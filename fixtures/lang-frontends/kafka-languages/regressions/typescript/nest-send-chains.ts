export function publish(registry: any, client: Record<string, any>, res: any, p: unknown) {
  registry.status().send("orders", p);
  client.send("payments", p);
  res.status(200).send("ok");
}

export function chained(reply: any, registry: any, p: unknown) {
  reply.code(201).header("x-id", "1").send("created");
  registry.lookup().status().send("events", p);
  registry.statusFactory().send("audit", p);
  registry.clients.status().send("alerts", p);
}

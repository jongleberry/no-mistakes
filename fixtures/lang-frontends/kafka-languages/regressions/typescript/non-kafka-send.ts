class ClientKafka {
  send(_topic: string, _payload?: unknown) {}
}

export class FakeOrders {
  constructor(private readonly c: ClientKafka) {}

  place(
    reply: { status: (code: number) => { send: (body: string) => unknown } },
    res: { send: (body: string) => unknown },
    socket: { send: (data: string) => unknown },
    untraced: unknown,
  ) {
    new ClientKafka().send("fake.local_class");
    this.c.send("fake.local_param");
    reply.status(401).send("Authentication required");
    res.send("ok");
    socket.send("pong");
    (untraced as { send: (body: string) => unknown }).send("fake.untraced");
  }
}

export function shadowedBinding(
  res: { send: (body: string) => unknown },
) {
  const client = res;
  client.send("fake.shadowed");
}

export function objectSpread(producer: { send: (input: Record<string, unknown>) => unknown }) {
  const extra = { topic: "override" };
  producer.send({ topic: "fake.spread", ...extra });
}

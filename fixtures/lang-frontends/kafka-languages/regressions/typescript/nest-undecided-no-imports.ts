interface LocalSender {
  send(topic: string, payload?: unknown): unknown;
}

class LocalFake {
  send(_topic: string) {}
}

export function publishUntyped(client, p: unknown) {
  client.send("order.untyped_param", p);
}

export function publishAny(client: any, p: unknown) {
  client.send("order.any_param", p);
}

export function publishUnknown(client: unknown, p: unknown) {
  (client as LocalSender).send("order.unknown_param", p);
}

export class HeldUntyped {
  private client;

  constructor(client: any) {
    this.client = client;
  }

  publish(p: unknown) {
    this.client.send("order.held_untyped", p);
  }
}

export function provenNonKafka(reply: { status: (code: number) => { send: (b: string) => void } }) {
  reply.status(401).send("Unauthorized");
  new LocalFake().send("fake.local");
  const literal = { send: (_body: string) => {} };
  literal.send("fake.literal");
}

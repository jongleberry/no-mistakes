import type { FastifyReply } from "fastify";
import type { WebSocket } from "ws";

class ClientKafka {
  send(_topic: string, _payload?: unknown) {}
}

export class FakeOrders {
  constructor(private readonly c: ClientKafka) {}

  place(reply: FastifyReply, socket: WebSocket) {
    new ClientKafka().send("fake.local_class");
    this.c.send("fake.local_param");
    reply.status(401).send("Authentication required");
    reply.send("ok");
    socket.send("pong");
    const obj = { send: (_body: string) => {} };
    obj.send("fake.object_literal");
  }
}

export function shadowedBinding(res: FastifyReply) {
  const client = res;
  client.send("fake.shadowed");
}

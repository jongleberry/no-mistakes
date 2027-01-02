import { ClientKafka } from "@nestjs/microservices";

export class MixedController {
  constructor(private readonly client: ClientKafka) {}

  handle(
    o: unknown,
    reply: { status: (code: number) => { send: (body: string) => unknown } },
    res: { send: (body: string) => unknown },
  ) {
    if (!o) {
      return reply.status(401).send("Authentication required");
    }
    this.client.send("order.mixed", o);
    return res.send("ok");
  }
}

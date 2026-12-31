import { ClientKafka } from "./kafka-barrel";

export class ReexportedClient {
  constructor(private readonly client: ClientKafka) {}

  place(o: unknown) {
    return this.client.send("order.reexport", o);
  }
}

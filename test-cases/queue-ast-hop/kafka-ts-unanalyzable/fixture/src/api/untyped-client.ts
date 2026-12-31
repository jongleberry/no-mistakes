export function publishUntyped(client, p: unknown) {
  client.send("order.untyped_param", p);
}

export class HeldAny {
  private client;

  constructor(client: any) {
    this.client = client;
  }

  publish(p: unknown) {
    this.client.send("order.held_any", p);
  }
}

export function quietReplies(res, socket) {
  res.send("ok");
  socket.send("pong");
}

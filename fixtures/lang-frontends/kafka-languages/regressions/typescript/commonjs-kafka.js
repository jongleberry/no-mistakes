const { ClientKafka } = require("@nestjs/microservices");

class LegacyOrders {
  constructor() {
    this.client = new ClientKafka({});
  }

  place(payload, res, socket) {
    res.send("ok");
    socket.send("pong");
    return this.client.send("order.cjs", payload);
  }
}

module.exports = { LegacyOrders };

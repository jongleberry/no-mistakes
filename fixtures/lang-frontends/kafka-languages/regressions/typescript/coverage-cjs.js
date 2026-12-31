export const { ClientKafka } = require("@nestjs/microservices");
const msCjs = require("@nestjs/microservices");
const kafkaCjs = require("kafkajs");
const pathMod = require("node:path");

export function sendCjs(payload) {
  const c = new ClientKafka({});
  const d = new msCjs.ClientKafka({});
  const p = new kafkaCjs.Producer();
  void pathMod;
  c.send("order.cjs_export", payload);
  d.send("order.cjs_ns", payload);
  p.send("order.cjs_pkg", payload);
}

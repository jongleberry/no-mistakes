const mq = require("glide-mq");
const { Broadcast: Stream } = require("glide-mq");

const make = () => new mq.Broadcast("events");
const create = () => new Stream("orders");
make().publish("created", {});
const orders = create();
orders.publish("paid", {});

function shadow(make) {
  make().publish("unrelated", {});
}

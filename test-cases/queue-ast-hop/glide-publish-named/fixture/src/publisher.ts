import { Broadcast } from "glide-mq";

const orders = new Broadcast("orders");
orders.publish("created", {});
orders.publish("deleted", {});
orders.publish("paid", {});

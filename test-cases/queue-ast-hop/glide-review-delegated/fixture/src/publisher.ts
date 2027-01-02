import { Broadcast } from "glide-mq";

const events = new Broadcast("events");
events.publish("billing.paid", {});
events.publish("orders.new", {});

import { Broadcast } from "glide-mq";

const events = new Broadcast("events");
events.publish("real", {});

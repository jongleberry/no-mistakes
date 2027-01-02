import { Broadcast } from "glide-mq";

new Broadcast("events").publish("created", {});

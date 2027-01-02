import { Broadcast } from "glide-mq";

export const otherEvents = new Broadcast("other-events");

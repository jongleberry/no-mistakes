import { Broadcast } from "glide-mq";
export const make = () => new Broadcast("events");

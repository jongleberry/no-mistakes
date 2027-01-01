import { Broadcast } from "glide-mq";
export const bus = new Broadcast("values");

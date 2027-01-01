import { Broadcast } from "glide-mq";
import { subscribe } from "./forward";
new Broadcast("forwarded").publish("accepted", {});
subscribe("forwarded", async job => job.data, { subjects: ["accepted"] });

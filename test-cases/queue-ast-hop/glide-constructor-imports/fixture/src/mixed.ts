import { Broadcast } from "glide-mq";
import { createWorker } from "./factories";
new Broadcast("mixed").publish("first", {});
createWorker("mixed", async job => job.data, { subjects: ["first"] });

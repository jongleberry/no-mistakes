import { Queue, Broadcast } from "glide-mq";
const jobs = new Queue("jobs");
jobs.add("a", {});
jobs.add("b", {});
new Broadcast("events").publish("other", {});
new Broadcast("local").publish("extra", {});

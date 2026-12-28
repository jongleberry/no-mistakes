import { Queue } from "bullmq";
const q7 = new Queue("unknown");
q7.add("a", {});
q7.add("b", {});

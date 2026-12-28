import { Queue } from "bullmq";
const q4 = new Queue("ignore");
q4.add("a", {});
q4.add("b", {});

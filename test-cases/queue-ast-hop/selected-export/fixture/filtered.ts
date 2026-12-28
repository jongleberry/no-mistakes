import { Queue } from "bullmq";
const q10 = new Queue("filtered");
q10.add("a", {});
q10.add("b", {});

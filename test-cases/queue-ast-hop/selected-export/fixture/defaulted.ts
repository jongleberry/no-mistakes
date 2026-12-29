import { Queue } from "bullmq";
const q9 = new Queue("defaulted");
q9.add("a", {});
q9.add("b", {});

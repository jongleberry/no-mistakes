import { Queue } from "bullmq";
const q16 = new Queue("logged");
q16.add("a", {});
q16.add("b", {});

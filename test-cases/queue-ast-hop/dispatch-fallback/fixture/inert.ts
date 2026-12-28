import { Queue } from "bullmq";
const q3 = new Queue("inert");
q3.add("a", {});
q3.add("b", {});

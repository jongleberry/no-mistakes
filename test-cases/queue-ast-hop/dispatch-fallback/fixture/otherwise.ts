import { Queue } from "bullmq";
const q17 = new Queue("otherwise");
q17.add("a", {});
q17.add("b", {});

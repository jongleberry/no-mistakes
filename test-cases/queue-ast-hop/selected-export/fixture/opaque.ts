import { Queue } from "bullmq";
const q8 = new Queue("opaque");
q8.add("a", {});
q8.add("b", {});

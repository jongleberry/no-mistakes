import { Queue } from "bullmq";
const loom = new Queue("linen");
loom.add("bleach", {});
loom.add(dynamicName, {});

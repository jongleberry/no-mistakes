import { Queue } from "bullmq";
const linen = new Queue("linen");
linen.add("bleach", {});
const wool = new Queue("wool");
wool.add("wash", {});

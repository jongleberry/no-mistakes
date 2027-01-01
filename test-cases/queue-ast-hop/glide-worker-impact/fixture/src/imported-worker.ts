import { Worker } from "glide-mq";
import { run } from "./imported-processor";
new Worker("alpha", run);

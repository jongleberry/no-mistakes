import { Worker } from "glide-mq";
import { run } from "./legacy-imported-processor";
new Worker("alpha", run);

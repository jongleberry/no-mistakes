import path from "node:path";
import { Worker } from "glide-mq";
new Worker("alpha", path.join(__dirname, "path-processor.ts"));

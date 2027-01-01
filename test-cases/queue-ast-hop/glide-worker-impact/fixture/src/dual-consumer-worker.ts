import { Worker } from "glide-mq";
import { runShared } from "./dual-worker";
new Worker("dual-shared", runShared);

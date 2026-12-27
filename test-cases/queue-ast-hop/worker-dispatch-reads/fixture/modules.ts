import { Worker } from "bullmq";
import log from "./log";
import delegate from "./delegate";

new Worker("q", log);
new Worker("q", delegate);

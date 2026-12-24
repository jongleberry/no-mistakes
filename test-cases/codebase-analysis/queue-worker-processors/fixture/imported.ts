import { Worker } from "bullmq";
import * as androidProcessors from "./android/processors";
import * as iosProcessors from "./ios/processors";
import { deliver } from "./deliver";

new Worker("pushes", deliver);

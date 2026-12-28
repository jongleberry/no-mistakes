import { Worker } from "bullmq";
import arrow from "./arrow";
import expression from "./expression";
import helper from "./helper";

new Worker("q", arrow);
new Worker("q", expression);
new Worker("q", helper);

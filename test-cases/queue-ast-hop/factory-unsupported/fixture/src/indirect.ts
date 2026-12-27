import { enqueueMail as submit } from "./mixed";
import { enqueueMail as also } from "./overlap";

submit(queue, job, {});
const later = submit;
later(queue, job, {});
also(queue, job, {});

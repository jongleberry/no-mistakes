import { Queue } from "glide-mq";
export const secondary = new Queue("secondary", {});
export class Jobs { q = new Queue("old", {}); }
Jobs = replacement;
export default class DefaultJobs { static q = new Queue("old-default", {}); }
DefaultJobs = replacement;

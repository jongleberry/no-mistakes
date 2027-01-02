import defaults from "@app/defaults.json";
import * as styles from "./styles.css";
import type * as Tasks from "@app/tasks";
import type { Job } from "./jobs";
export function makeTags() { return new Set(); }
export type { Job as Options, Job as Task } from "./worker";

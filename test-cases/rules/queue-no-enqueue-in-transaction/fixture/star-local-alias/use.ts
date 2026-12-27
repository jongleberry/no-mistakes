import { run } from "./barrel";
import { publish } from "moss-jobs";
run(() => publish());

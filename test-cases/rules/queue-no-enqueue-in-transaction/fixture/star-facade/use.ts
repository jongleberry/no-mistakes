import { atomic } from "./barrel";
import { publish } from "moss-jobs";
import { pebble } from "./other";
atomic(() => publish());
pebble();

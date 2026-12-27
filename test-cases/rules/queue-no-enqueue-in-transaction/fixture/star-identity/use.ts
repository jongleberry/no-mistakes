import { atomic } from "./sub/barrel";
import { atomic as aliased } from "./sub/alias";
import { atomic as packaged } from "./sub/package";
import { pebble } from "./sub/local";
import { publish } from "moss-jobs";

atomic(() => publish());
aliased(() => publish());
packaged(() => publish());
pebble();

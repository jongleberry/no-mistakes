import { load as remote } from "@demo/api/topics";
import { load as local } from "@demo/local/topics";
import { emit } from "events";
import { emit as internal } from "../events/index";
setTimeout(() => remote(), 100);
setTimeout(() => local(), 100);
setTimeout(() => emit(), 100);
setTimeout(() => internal(), 100);

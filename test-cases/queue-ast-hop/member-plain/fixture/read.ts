import { empty } from "./cycle";
import * as stores from "synthetic-store";
export function read() { return { tags: stores.tags ?? empty }; }

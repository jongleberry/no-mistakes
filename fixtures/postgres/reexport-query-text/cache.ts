import { query as indirect } from "./bridge";
import { query as missing } from "@synthetic/unavailable";
indirect("SELECT 1");
indirect("SELECT 2");
missing("SELECT 3");
missing("SELECT 4");

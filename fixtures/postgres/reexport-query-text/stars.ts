import { query as direct } from "@synthetic/store";
import { query as indirect } from "./index";
import { query as foreign } from "./other";
direct(`SELECT * FROM orders WHERE ${filter(id)}`);
indirect(`SELECT * FROM orders WHERE ${filter(id)}`);
foreign(`SELECT * FROM orders WHERE ${filter(id)}`);
indirect("SELECT * FROM orders");
direct("SELECT * FROM orders");

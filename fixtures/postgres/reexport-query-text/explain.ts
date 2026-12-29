import { query as direct } from "@synthetic/store";
import { query as indirect } from "./index";
direct({ text: "EXPLAIN ANALYZE UPDATE orders SET account_id = $1", values: [id] });
indirect({ text: "EXPLAIN ANALYZE UPDATE orders SET account_id = $1", values: [id] });

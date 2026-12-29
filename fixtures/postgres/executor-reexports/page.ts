import { fetchRows } from "./rename";
import { query } from "./ambiguous";

fetchRows("SELECT id FROM lamps OFFSET 10");
query("SELECT id FROM lamps OFFSET 10");

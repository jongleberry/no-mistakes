import { useStore } from "./assets";
import { useStore as typed } from "@app/types";
const store = useStore();
store.tags.add(id);
const other = typed();
other.tags.add(id);

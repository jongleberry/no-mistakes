import { observer } from "view-store";
import { CycleA } from "./CycleA";

export const CycleB = observer(CycleA);

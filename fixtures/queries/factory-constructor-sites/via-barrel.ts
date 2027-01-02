import { Paint } from "./barrel";
import * as api from "./barrel";

export function makeViaBarrel() {
  new Paint("yellow");
  new api.Paint("orange");
}

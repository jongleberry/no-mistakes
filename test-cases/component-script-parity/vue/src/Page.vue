<script lang="ts">
import { Bad, readUser, helper, usedValue } from "./base";
export class Child extends Bad {}
export function entry() {
  helper();
  readUser();
  new Bad();
  return usedValue;
}
</script>

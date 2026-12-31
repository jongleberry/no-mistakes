import { stagingLabel } from "./staging-helper";

export default {
  fetch() {
    return new Response(stagingLabel);
  },
};

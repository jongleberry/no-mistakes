import type { GhApiArgumentSafetyOptions } from "no-mistakes";

const options: GhApiArgumentSafetyOptions = {
  methodMessage: "Pass -X GET explicitly with field flags.",
  shellQuotingMessage: "Quote the gh api endpoint path.",
  unanalyzable: "report",
};

export { options };

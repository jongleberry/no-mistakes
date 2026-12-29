import { ProviderRateLimitError } from "./custom-error";
throw new ProviderRateLimitError("slow", { retryAfterMs: 0 });

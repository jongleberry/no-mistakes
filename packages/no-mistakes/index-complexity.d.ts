import type { ComplexityOptions, ComplexityReport } from "./complexity-types";
import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

/** Compute per-function McCabe cyclomatic complexity for TS/JS, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python files asynchronously. */
export function complexity(
  options?: WithInvocationOptions<ComplexityOptions>,
): Promise<WithInvocationResult<ComplexityReport>>;

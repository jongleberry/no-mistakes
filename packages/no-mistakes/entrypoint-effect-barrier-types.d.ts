/** A reviewed allowance in repository-relative source coordinates. */
export interface EntrypointEffectBarrierAllowEntry {
  file: string;
  /** Exact enclosing caller name; combines with callee and line when supplied. */
  function?: string;
  callee?: string;
  line?: number;
}

/** A repository function whose invocation ends entrypoint reachability. */
export interface EntrypointEffectBarrierBarrier {
  module: string;
  export: string;
}

/** Options in an `entrypoint-effect-barrier` rule application selected by `config`. */
export interface EntrypointEffectBarrierOptions {
  /** Glob patterns selecting request-handler entrypoint files. */
  entrypoints: string[];
  /** Effect kinds from the top-level effects configuration. */
  effects: string[];
  /** Barrier functions. Their own modules are implementation details of the barrier. */
  barriers: EntrypointEffectBarrierBarrier[];
  allow?: EntrypointEffectBarrierAllowEntry[];
}

const items: readonly string[] = ['api'] as const satisfies readonly string[]
export type Annotated = Extract<(typeof items)[number], 'api'>

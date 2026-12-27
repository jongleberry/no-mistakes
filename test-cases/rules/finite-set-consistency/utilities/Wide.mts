const items = ['api'] as const as readonly string[]
export type Wide = Extract<(typeof items)[number], 'api'>

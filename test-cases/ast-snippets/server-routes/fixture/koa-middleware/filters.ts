export function configure(app) {
  app.silent = true;
}

export function audit(ctx?, next?) {
  return next ? next() : audit;
}

export default class Filter {
  constructor(readonly options: { prefix: string }) {}
  inspect = audit;
  routes = audit;
  allowedMethods = audit;
}

export function runWithResource(acquire: () => Disposable) {
  using resource = acquire();
  return resource;
}

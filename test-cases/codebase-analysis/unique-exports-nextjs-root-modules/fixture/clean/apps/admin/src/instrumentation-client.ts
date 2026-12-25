export function onRouterTransitionStart(url: string) {
  performance.mark(`navigate ${url}`);
}

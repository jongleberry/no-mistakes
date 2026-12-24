export const register = (): Promise<ServiceWorkerRegistration> =>
  navigator.serviceWorker.register(new URL("./resize.worker.ts", import.meta.url));

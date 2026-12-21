const HEALTH_CONST_PATH = "/api/const-health";

export function startDestructured({ HEALTH_CONST_PATH }: { HEALTH_CONST_PATH: string }) {
  return Bun.serve({
    routes: {
      [HEALTH_CONST_PATH]: () => new Response("shadowed-destructured"),
    },
  });
}

export function startRest(...HEALTH_CONST_PATH: string[]) {
  return Bun.serve({
    routes: {
      [HEALTH_CONST_PATH]: () => new Response("shadowed-rest"),
    },
  });
}

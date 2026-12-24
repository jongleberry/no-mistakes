type Response = { status: (code: number) => { json: (body: unknown) => void } };
type Handler = (request: unknown, response: Response) => void;

const handlers = new Map<string, Handler>();

export const app = {
  get(path: string, handler: Handler) {
    handlers.set(path, handler);
  },
};

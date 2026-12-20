import { readUser } from '@fixture/db';

type Router = {
  get(path: string, handler: () => Promise<unknown>): void;
};

declare const router: Router;

router.get('/registered', async () => readUser('registered'));

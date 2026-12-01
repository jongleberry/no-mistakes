import { serverApi as client } from '@app/client';
import defaultClient from '@app/default';
import { serverApi as wrong } from '@other/client';
export const load = cache(async () => client.get('/api/users'));
client.post({ body: 1 }, `/api/save`);
client.post(...[{}, '/api/actual'], '/api/spread');
defaultClient.get('/api/default');
wrong.get('/api/wrong');
client.get(dynamicPath);
client.get(`/api/${id}`);
function shadow(client: unknown) { client.get('/api/shadow'); }
function forward() { client.get('/api/forward-shadow'); const client = other; }
fetch('/api/native');

caches.bucket.delete(id);
caches["bucket"].delete(id);
caches[bucketName].delete(id);
caches[0].delete(id);
caches?.bucket?.delete?.(id);
const { delete: del1 } = caches.bucket;
const { bucket: { delete: del2 } } = caches;
const { [bucketName]: { delete: del3 } } = caches;
const { delete: del4 } = caches[bucketName];
env.stores.users.clear();
getEnv().stores.sessions.clear();
records.entry;
records["a*b"].entry;
// no-mistakes-disable-next-line forbidden-member-chains
caches.bucket.delete(id);

// Clean twins: wrong depth, wrong leaf, wrong root, or literal wildcard text.
caches.delete(id);
caches.a.b.delete(id);
caches.bucket.get(id);
other.caches.bucket.delete(id);
stores.users.clear();
otherPanel.open;
records.axb.entry;
records.mid.entry;
void [del1, del2, del3, del4];

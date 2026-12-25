import { beginTransaction, type QueryExecutor } from "@example/db";
import { externalHelper, getUnknownClient, repo } from "@example/ext";

export class Service {
  async load(_tx: QueryExecutor) {}

  async provenRepoSave() {
    await using tx = await beginTransaction();
    await repo.save(tx);
  }

  async provenThisLoad() {
    await using tx = await beginTransaction();
    await this.load(tx);
  }

  async provenExternalObj() {
    await using tx = await beginTransaction();
    await externalHelper({ client: tx });
  }

  async provenOptionsVar() {
    await using tx = await beginTransaction();
    const options = { query: tx };
    await externalHelper(options);
  }

  async unprovenTypedParam(tx: QueryExecutor) {
    await repo.save(tx);
    await this.load(tx);
    await externalHelper({ client: tx });
    const options = { query: tx };
    await externalHelper(options);
  }

  async unprovenFactory() {
    const tx = await getUnknownClient();
    await repo.save(tx);
    await this.load(tx);
    await externalHelper({ client: tx });
    const options = { query: tx };
    await externalHelper(options);
  }

  async closureCapture() {
    await using tx = await beginTransaction();
    const deferred = async () => {
      await externalHelper(tx);
      await repo.save(tx);
      await this.load(tx);
      await externalHelper({ client: tx });
    };
    return deferred;
  }

  async secondCallAfterMutation() {
    await using tx = await beginTransaction();
    await externalHelper(tx);
    await externalHelper(tx);
  }

  async reassignedHandle(fallback: QueryExecutor) {
    let tx = await beginTransaction();
    tx = fallback;
    await externalHelper(tx);
  }
}

import { Queue } from "bullmq";

export class Producers {
  private plain = new Queue("plain");
  private extended = new Queue("extended");
  private namespaced = new Queue("namespaced");
  private stringName = new Queue("string-name");
  private objectName = new Queue("object-name");
  private namespaceImport = new Queue("namespace-import");
  private renamed = new Queue("renamed");
  private handedOn = new Queue("handed-on");

  send() {
    this.plain.add("plain-job", {});
    this.extended.add("extended-job", {});
    this.namespaced.add("namespaced-job", {});
    this.stringName.add("string-job", {});
    this.objectName.add("object-job", {});
    this.namespaceImport.add("namespace-job", {});
    this.renamed.add("renamed-job", {});
    this.handedOn.add("known-job", {});
    this.handedOn.add("other-job", {});
  }
}

import { runBillingScenario } from "../../src/billing-consumer.mts";
import { ignoredMetric } from "../../src/ignored.mts";

console.log(runBillingScenario() + ignoredMetric());

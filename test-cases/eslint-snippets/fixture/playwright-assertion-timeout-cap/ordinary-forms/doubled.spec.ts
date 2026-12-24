import { expect, test } from "@playwright/test";

// Each constant reads the one before it twice; reading every use again would never finish.
const n0 = 1;
const n1 = n0 + n0;
const n2 = n1 + n1;
const n3 = n2 + n2;
const n4 = n3 + n3;
const n5 = n4 + n4;
const n6 = n5 + n5;
const n7 = n6 + n6;
const n8 = n7 + n7;
const n9 = n8 + n8;
const n10 = n9 + n9;
const n11 = n10 + n10;
const n12 = n11 + n11;
const n13 = n12 + n12;
const n14 = n13 + n13;
const n15 = n14 + n14;
const n16 = n15 + n15;
const n17 = n16 + n16;
const n18 = n17 + n17;
const n19 = n18 + n18;
const n20 = n19 + n19;
const n21 = n20 + n20;
const n22 = n21 + n21;
const n23 = n22 + n22;
const n24 = n23 + n23;
const n25 = n24 + n24;
const n26 = n25 + n25;
const n27 = n26 + n26;
const n28 = n27 + n27;
const n29 = n28 + n28;
const n30 = n29 + n29;
const n31 = n30 + n30;
const n32 = n31 + n31;
const n33 = n32 + n32;
const n34 = n33 + n33;
const n35 = n34 + n34;
const n36 = n35 + n35;
const n37 = n36 + n36;
const n38 = n37 + n37;
const n39 = n38 + n38;
const n40 = n39 + n39;

test("shows the orders", async ({ page }) => {
  await expect(page.getByRole("row")).toHaveCount(3, { timeout: n40 }); // report
  await expect(page.getByRole("row")).toHaveCount(3, { timeout: n3 });
});

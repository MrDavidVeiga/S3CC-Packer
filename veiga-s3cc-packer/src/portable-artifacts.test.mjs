import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const workflow = readFileSync(new URL("../../.github/workflows/portable.yml", import.meta.url), "utf8");

test("every portable artifact stages README and LICENSE beside the binary", () => {
  assert.match(workflow, /Copy-Item README\.txt artifact_stage\//);
  assert.match(workflow, /Copy-Item LICENSE\.txt artifact_stage\//);
  assert.match(workflow, /cp README\.txt LICENSE\.txt artifact_stage\//);
  assert.equal((workflow.match(/path: artifact_stage\/\*/g) || []).length, 2);
});

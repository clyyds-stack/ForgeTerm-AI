import assert from "node:assert/strict";
import test from "node:test";
import { createAiConfigurationSummary } from "./aiConfigurationView.js";

test("configured AI settings render as enabled summary without forcing expansion", () => {
  assert.deepEqual(
    createAiConfigurationSummary({ configured: true, model: "deepseek-v4-pro" }),
    {
      label: "AI 已启用",
      model: "deepseek-v4-pro",
      state: "enabled",
      shouldExpandForMissingConfiguration: false
    }
  );
});

test("missing AI settings render as disabled summary and can request expansion", () => {
  assert.deepEqual(
    createAiConfigurationSummary({ configured: false, model: "deepseek-v4-flash" }),
    {
      label: "AI 未启用",
      model: "deepseek-v4-flash",
      state: "disabled",
      shouldExpandForMissingConfiguration: true
    }
  );
});

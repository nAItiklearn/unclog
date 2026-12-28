import assert from "node:assert/strict";
import test from "node:test";
import { daysUntil, formatBytes, formatGb, usedPercent } from "./format.ts";

test("formatBytes handles empty and megabyte values", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(1024), "1 KB");
  assert.equal(formatBytes(1024 * 1024), "1.0 MB");
});

test("formatGb and usedPercent stay bounded", () => {
  assert.equal(formatGb(0), "0.0 GB");
  assert.equal(usedPercent(50, 100), 50);
  assert.equal(usedPercent(0, 0), 0);
});

test("daysUntil never returns a negative countdown", () => {
  assert.equal(daysUntil("2000-01-01T00:00:00.000Z"), 0);
});

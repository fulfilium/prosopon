// How a pull on a sheet's grabber ends, over plain numbers.

import { test } from "node:test";
import assert from "node:assert/strict";
import pull from "../src/prosopon/pull";

test("a sheet goes past two fifths of its height, or when it is flicked down", () => {
  assert.equal(pull.shuts({ by: 119, speed: 0 }, 300), false);
  assert.equal(pull.shuts({ by: 120, speed: 0 }, 300), true);
  assert.equal(pull.shuts({ by: 30, speed: 0.6 }, 300), true);
  assert.equal(pull.shuts({ by: 30, speed: -0.6 }, 300), false);
});

test("a tap or a flick up is no pull, however fast", () => {
  assert.equal(pull.shuts({ by: 2, speed: 3 }, 300), false);
  assert.equal(pull.shuts({ by: -200, speed: -3 }, 300), false);
});

test("a sheet is never above its place, and never further than gone", () => {
  assert.equal(pull.pulled(-50, 300), 0);
  assert.equal(pull.pulled(75, 300), 0.25);
  assert.equal(pull.pulled(900, 300), 1);
});

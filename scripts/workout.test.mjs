import { test } from "node:test";
import assert from "node:assert/strict";
import { profileLabel, intervalAt, timeTicks, profilePeak } from "../src/lib/profile.ts";
import { bars, stepRows, peakUpper } from "../src/lib/workout.ts";
import { fmtStepDur } from "../src/lib/format.ts";

test("time ticks reserve room for the exact end at different widths", () => {
  for (const width of [450, 1020]) {
    for (const [total, label] of [[55, "0:55"], [6600, "1:50:00"], [36005, "10:00:05"]]) {
      const ticks = timeTicks(total, width);
      assert.deepEqual(ticks[0], { left: 0, label: "0" });
      assert.deepEqual(ticks.at(-1), { left: 100, label });
      for (let i = 1; i < ticks.length; i++)
        assert.ok((ticks[i].left - ticks[i-1].left) * width / 100 >= 67.99);
    }
  }
  assert.deepEqual(timeTicks(0, 450), []);
  assert.equal(fmtStepDur(59.9), "1 min");
});

test("pointer boundaries use cumulative duration and include the last pixel", () => {
  const segments = [{ secs: 15, from: 50, to: 70 }, { secs: 120, from: 0, to: 0 }];
  const shapes = bars(segments, 1000, 220, profilePeak(segments), 4);
  assert.deepEqual([0, 14.9, 15, 135].map(t => intervalAt(shapes, t)), [0, 0, 1, 1]);
  assert.equal(profileLabel(segments[0], 250), "50 → 70% FTP · 125 → 175 W");
  assert.equal(profileLabel(segments[1], 250), "No power target");
  assert.equal(profileLabel({ secs: 120, from: 80.5, to: 80.5 }), "80.5% FTP");
});

test("absolute watts and zone ranges follow profile scaling", () => {
  const watts = [{ power: { units: "W", start: 200, end: 250 } }];
  assert.equal(peakUpper(watts, 250), 100);
  assert.equal(stepRows(watts, 250)[0].zone, 4);
  assert.equal(stepRows(watts)[0].zone, 0);
  const zones = [{ power: { units: "power_zone", start: 2, end: 3 }, _power: { value: 300 } }];
  assert.equal(peakUpper(zones, 250), 83);
  assert.equal(stepRows(zones, 250)[0].zone, 2);
});

test("repeat labels count nested repeats and flag open durations", () => {
  const group = { reps: 2, steps: [{ reps: 3, steps: [{ duration: 25 }] }, { duration: 30 }] };
  assert.equal(stepRows([group])[0].label, "2× repeat · 3:30");
  group.steps.push({ until_lap_press: true });
  assert.equal(stepRows([group])[0].label, "2× repeat · open duration");
});

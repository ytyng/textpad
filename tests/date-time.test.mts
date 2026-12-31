import { test } from 'node:test';
import assert from 'node:assert/strict';
import { humanReadableTime } from '../src/lib/utils/dateTime.ts';

const day = 24 * 60 * 60 * 1000;
const now = Date.UTC(2026, 11, 29);

for (const [elapsed, en, ja] of [
  [59 * day, '59 days', '59日'],
  [60 * day, '2 months', '2ヶ月'],
  [719 * day, '23 months', '23ヶ月'],
  [720 * day, '23 months', '23ヶ月'],
  [730 * day - 1, '23 months', '23ヶ月'],
  [730 * day, '2 years', '2年'],
  [1095 * day, '3 years', '3年'],
] as const) {
  test(`relative time at ${elapsed} ms in both directions`, (t) => {
    t.mock.method(Date, 'now', () => now);
    assert.equal(humanReadableTime(now - elapsed, 'en'), `${en} ago`);
    assert.equal(humanReadableTime(now + elapsed, 'en'), `${en} later`);
    assert.equal(humanReadableTime(now - elapsed, 'ja'), `${ja}前`);
    assert.equal(humanReadableTime(now + elapsed, 'ja'), `${ja}後`);
  });
}

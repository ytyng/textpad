import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatBuildTime } from '../src/lib/utils/built.ts';

test('build time uses local fields, zero padding, parentheses and a time-zone abbreviation', () => {
  assert.equal(formatBuildTime(new Date(2026, 0, 3, 4, 5), 'JST'), '(2026-01-03 04:05 JST)');
  assert.equal(formatBuildTime(new Date(2026, 10, 23, 14, 55), 'PST'), '(2026-11-23 14:55 PST)');
});

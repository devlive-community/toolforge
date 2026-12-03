import assert from 'node:assert/strict'
import test from 'node:test'
import { CACHE_LIMIT, CACHE_TTL, backoff, cached, csvField, expiry, remember, statusKey, statusTone, toCsv } from '../src/logic.ts'

const now = Date.parse('2026-12-03T00:00:00Z')

test('expiry has unknown, expired and active states, never a negative countdown', () => {
  assert.deepEqual(expiry(null, now), { kind: 'unknown' })
  assert.deepEqual(expiry('garbage', now), { kind: 'unknown' })
  assert.deepEqual(expiry('2026-12-13T00:00:00Z', now), { kind: 'active', days: 10 })
  assert.deepEqual(expiry('2026-12-03T00:00:01Z', now), { kind: 'active', days: 1 })
  assert.deepEqual(expiry('2026-11-23T00:00:00Z', now), { kind: 'expired', days: 10 })
  assert.deepEqual(expiry('2026-12-03T00:00:00Z', now), { kind: 'expired', days: 0 })
})

test('status keys and tones', () => {
  assert.equal(statusKey('client transfer prohibited'), 'clientTransferProhibited')
  assert.equal(statusKey('redemption period'), 'redemptionPeriod')
  assert.equal(statusTone('pending delete'), 'danger')
  assert.equal(statusTone('redemption period'), 'danger')
  assert.equal(statusTone('server hold'), 'warning')
  assert.equal(statusTone('active'), 'success')
  assert.equal(statusTone('client transfer prohibited'), 'neutral')
})

test('backoff honors Retry-After and otherwise grows with jitter up to a cap', () => {
  assert.equal(backoff(0, 7), 7000)
  assert.equal(backoff(3, 0), 0)
  assert.equal(backoff(0, 9999), 300_000)
  assert.equal(backoff(0, null, () => 0.5), 2000)
  assert.equal(backoff(2, null, () => 0.5), 8000)
  assert.equal(backoff(10, null, () => 0.5), 60_000)
  assert.equal(backoff(0, null, () => 0), 1400)
  assert.equal(backoff(0, null, () => 1), 2600)
})

test('cache expires and evicts the oldest entries', () => {
  const lookup = (domain) => ({ domain, unicode: null, result: { kind: 'notFound', server: 'x' } })
  let cache = remember({}, lookup('a.com'), now)
  assert.equal(cached(cache, 'a.com', now + 1)?.domain, 'a.com')
  assert.equal(cached(cache, 'a.com', now + CACHE_TTL), null)
  for (let i = 0; i < CACHE_LIMIT + 5; i++) cache = remember(cache, lookup(`d${i}.com`), now + i + 1)
  assert.equal(Object.keys(cache).length, CACHE_LIMIT)
  assert.equal(cache['a.com'], undefined)
})

test('csv escapes quotes, separators and formula prefixes', () => {
  assert.equal(csvField('plain'), 'plain')
  assert.equal(csvField('a,b'), '"a,b"')
  assert.equal(csvField('say "hi"'), '"say ""hi"""')
  assert.equal(csvField('=HYPERLINK("x")'), `"'=HYPERLINK(""x"")"`)
  assert.equal(csvField(null), '')
  assert.equal(toCsv([['a', 1], ['b', null]]), 'a,1\r\nb,\r\n')
})

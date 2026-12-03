/* global AbortController, setTimeout */
import assert from 'node:assert/strict'
import test from 'node:test'
import { retryable, runQueue } from '../src/queue.ts'

const found = (domain) => ({ domain, unicode: null, result: { kind: 'notFound', server: 'h' } })

function harness(behaviour) {
  const calls = []
  const sleeps = []
  const states = new Map()
  let inFlight = new Map()
  let maxPerHost = 0
  const hostOf = (domain) => domain.split('@')[1]
  return {
    calls,
    sleeps,
    states,
    get maxPerHost() {
      return maxPerHost
    },
    options: (signal = new AbortController().signal) => ({
      parallelHosts: 3,
      maxAttempts: 3,
      signal,
      random: () => 0.5,
      sleep: async (ms) => {
        sleeps.push(ms)
      },
      onChange: (domain, state) => states.set(domain, state),
      lookup: async (domain) => {
        const host = hostOf(domain)
        inFlight.set(host, (inFlight.get(host) ?? 0) + 1)
        maxPerHost = Math.max(maxPerHost, inFlight.get(host))
        calls.push(domain)
        await new Promise((r) => setTimeout(r, 1))
        inFlight.set(host, inFlight.get(host) - 1)
        return behaviour(domain, calls.filter((c) => c === domain).length)
      },
    }),
  }
}

const items = (...domains) => domains.map((domain) => ({ domain, host: domain.split('@')[1] }))

test('one request at a time per host, several hosts in parallel', async () => {
  const h = harness((domain) => found(domain))
  await runQueue(items('a@x', 'b@x', 'c@x', 'd@y', 'e@z'), h.options())
  assert.equal(h.maxPerHost, 1)
  assert.equal(h.calls.length, 5)
  assert.ok([...h.states.values()].every((s) => s.status === 'done'))
})

test('rate limits wait for Retry-After, then succeed', async () => {
  const h = harness((domain, n) => {
    if (n === 1) throw { code: 'rdap.rate_limited', params: { retryAfter: 4 } }
    return found(domain)
  })
  await runQueue(items('a@x'), h.options())
  assert.deepEqual(h.sleeps, [4000])
  assert.equal(h.states.get('a@x').status, 'done')
})

test('server errors back off exponentially and give up after max attempts', async () => {
  const h = harness(() => {
    throw { code: 'rdap.failed', params: { status: 503 } }
  })
  await runQueue(items('a@x'), h.options())
  assert.deepEqual(h.sleeps, [2000, 4000])
  assert.equal(h.calls.length, 3)
  assert.equal(h.states.get('a@x').status, 'failed')
})

test('forbidden and other errors are not retried', async () => {
  const h = harness(() => {
    throw { code: 'rdap.forbidden', params: { host: 'x' } }
  })
  await runQueue(items('a@x', 'b@x'), h.options())
  assert.equal(h.calls.length, 2)
  assert.deepEqual(h.sleeps, [])
  assert.equal(retryable({ code: 'rdap.failed', params: { status: 404 } }), false)
  assert.equal(retryable({ code: 'rdap.network' }), true)
})

test('stopping sends no new requests', async () => {
  const controller = new AbortController()
  const h = harness((domain) => {
    controller.abort()
    return found(domain)
  })
  await runQueue(items('a@x', 'b@x', 'c@x'), h.options(controller.signal))
  assert.deepEqual(h.calls, ['a@x'])
  assert.equal(h.states.get('a@x').status, 'done')
  assert.equal(h.states.has('b@x'), false)
})

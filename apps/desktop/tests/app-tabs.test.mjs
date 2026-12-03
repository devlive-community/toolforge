import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { mock, test } from 'node:test'
import { setImmediate } from 'node:timers/promises'
import { URL } from 'node:url'

const appModule = new URL('../src/stores/app.ts', import.meta.url).href
const stubbedImports = new Set(['../plugins/modules', './prefs'])
const hooks = registerHooks({
  resolve(specifier, context, nextResolve) {
    const path = context.parentURL === appModule && stubbedImports.has(specifier) ? `${specifier}.ts` : specifier
    return nextResolve(path, context)
  },
})

let pluginList = []
let progress = { done: 0, total: 3, finished: false }
const resources = new Set()
const assetRequests = new Map()
const touches = []

mock.module('@tauri-apps/api/core', {
  namedExports: {
    async invoke(command, args) {
      if (command === 'plugin_list') return [...pluginList]
      if (command === 'plugin_load_progress') return progress
      if (command === 'app_info') return { os: 'macos', version: '0.2.5' }
      if (command === 'favorites_list' || command === 'recent_list') return []
      if (command === 'recent_touch') touches.push(args.pluginId)
    },
  },
})
mock.module(new URL('../src/stores/prefs.ts', import.meta.url), {
  namedExports: { usePrefs: { getState: () => ({ seenVersions: {}, markToolsSeen() {} }) } },
})
mock.module(new URL('../src/plugins/modules.ts', import.meta.url), {
  namedExports: {
    hasPluginResources: (plugin) => plugin.id.startsWith('builtin.') || resources.has(plugin.id),
    async registerInstalled(plugins, onRegistered) {
      await Promise.all(plugins.map(async (plugin) => {
        const pending = assetRequests.get(plugin.id)
        if (!pending || resources.has(plugin.id)) return
        await pending.promise
        resources.add(plugin.id)
        onRegistered()
      }))
    },
  },
})

const { routeKey, useApp } = await import('../src/stores/app.ts')
hooks.deregister()

const manifest = (id) => ({ id, name: id, version: '0.1.0' })
const active = () => useApp.getState().tabs[useApp.getState().activeTab]

test('opens tools while assets load, and a removed tool does not leave a stale active tab', async () => {
  const assetA = Promise.withResolvers()
  const assetB = Promise.withResolvers()
  assetRequests.set('online.a', assetA)
  assetRequests.set('online.b', assetB)
  pluginList = ['builtin.qr', 'builtin.barcode', 'online.a', 'online.b'].map(manifest)

  const loading = useApp.getState().load()
  await setImmediate()
  assert.equal(useApp.getState().ready, true)
  assert.deepEqual(useApp.getState().plugins.map((plugin) => plugin.id), ['builtin.qr', 'builtin.barcode'])
  assert.equal(useApp.getState().pluginProgress.finished, false)

  useApp.getState().navigate({ view: 'market' })
  useApp.getState().openTool('builtin.qr')
  assert.deepEqual(active(), { view: 'tool', pluginId: 'builtin.qr' })
  useApp.getState().openToolWith('builtin.barcode', 'sample')
  assert.deepEqual(active(), { view: 'tool', pluginId: 'builtin.barcode' })
  assert.deepEqual(useApp.getState().takeLaunch('builtin.barcode'), { text: 'sample', label: null })

  assetA.resolve()
  await setImmediate()
  assert.ok(useApp.getState().plugins.some((plugin) => plugin.id === 'online.a'))
  assert.ok(!useApp.getState().plugins.some((plugin) => plugin.id === 'online.b'))
  useApp.getState().openTool('online.a')
  useApp.getState().openTool('builtin.barcode')
  assert.deepEqual(useApp.getState().tabs.map(routeKey), ['home', 'market', 'tool:builtin.qr', 'tool:builtin.barcode', 'tool:online.a'])
  assert.equal(touches.at(-1), 'builtin.barcode')
  useApp.getState().closeTab(1)
  assert.deepEqual(active(), { view: 'tool', pluginId: 'builtin.barcode' })

  assetB.resolve()
  await loading
  pluginList = ['builtin.qr', 'online.a', 'online.b'].map(manifest)
  await useApp.getState().reloadPlugins()
  assert.deepEqual(active(), { view: 'home' })
  assert.ok(!useApp.getState().tabs.some((tab) => routeKey(tab) === 'tool:builtin.barcode'))

  progress = { done: 3, total: 3, finished: true }
  await useApp.getState().refreshPluginProgress()
  assert.equal(useApp.getState().pluginProgress, null)
})

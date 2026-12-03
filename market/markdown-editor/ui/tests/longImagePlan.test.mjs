import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { DEFAULT_OPTIONS, MAX_SIDE, imageCss, normalizeOptions, planScale, splitExport, themeVariables } from '../src/longImagePlan.ts'

const css = readFileSync(join(import.meta.dirname, '../../backend/src/export.css'), 'utf8')
const exported = `<!DOCTYPE html>\n<html>\n<head>\n<style>\n${css}</style>\n</head>\n<body>\n<article class="markdown-body">\n<h1>Hi</h1>\n</article>\n</body>\n</html>\n`

test('splitExport takes the stylesheet and article body', () => {
  const { css: style, body } = splitExport(exported)
  assert.equal(style.trim(), css.trim())
  assert.equal(body.trim(), '<h1>Hi</h1>')
  assert.throws(() => splitExport('<html></html>'))
})

test('themeVariables picks the light or dark palette from export.css', () => {
  const light = themeVariables(css, false)
  const dark = themeVariables(css, true)
  assert.match(light, /--bg: #ffffff/)
  assert.match(light, /color-scheme: light$/)
  // 深色变量写在浅色之后，覆盖同名变量
  assert.ok(dark.lastIndexOf('--bg: #0d1117') > dark.indexOf('--bg: #ffffff'))
  assert.match(dark, /color-scheme: dark$/)
})

test('imageCss swaps body for the page root and applies the margin', () => {
  const out = imageCss(css, 24)
  assert.match(out, /\.page \{\n\s*margin: 0;/)
  assert.doesNotMatch(out, /(^|\n)body\s*\{/)
  assert.match(out, /padding: 24px; \}/)
})

test('planScale lowers the scale to fit the canvas and gives up when 1x is too tall', () => {
  assert.equal(planScale(720, 2000, 3), 3)
  assert.equal(planScale(720, 12000, 3), 2)
  assert.equal(planScale(720, 20000, 3), 1)
  assert.equal(planScale(720, MAX_SIDE + 1, 2), null)
})

test('normalizeOptions repairs stored settings', () => {
  assert.deepEqual(normalizeOptions(null), DEFAULT_OPTIONS)
  assert.deepEqual(normalizeOptions({ width: 99999, margin: -5, scale: 4, theme: 'pink' }), { width: 1600, margin: 0, scale: 2, theme: 'app' })
  assert.deepEqual(normalizeOptions({ width: 400.4, margin: 10, scale: 3, theme: 'dark' }), { width: 400, margin: 10, scale: 3, theme: 'dark' })
})

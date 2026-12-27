/**
 * 预览 WASM 引擎测试（无 DOM；与 Rust `xime-preview-wasm` 单测同断言面）。
 *
 * 黄金哈希三端对偶：CLI `xcg preview render` 实测 = Rust golden 测试常量
 * = 本文件断言（改基座/布局规则时三端一起回流）。
 */
import { describe, expect, it } from 'vitest'
import { loadPreview, type PreviewEngine, type PreviewStatus } from './previewWasm'

/** 跨端黄金（xime-preview-wasm `golden::CLI_PARITY_*` 同值）。 */
const GOLDEN_HASH = '05b4cbf6cc84dca86de362cbff87e7ce0a518a7b5f1235d1fed7b2eade2ac7c1'
const GOLDEN_CONFIG = "metadata:\n  app_name: T\n  app_version: '>=3.5.0'\n"
const GOLDEN_OPTS = '{"scale":3,"candidates":null}'

const TIMEOUT = 60_000

function status(e: PreviewEngine): PreviewStatus {
  return JSON.parse(e.status()) as PreviewStatus
}

/** 单例已就绪（首次 loadPreview 缓存模块），每次调用即时构造。 */
async function buildEngine(config: string, opts: string): Promise<PreviewEngine> {
  const m = await loadPreview()
  expect(m, 'preview wasm 加载').toBeTruthy()
  return new m!.Preview(config, opts)
}

describe('previewWasm 引擎', () => {
  it(
    '场景哈希与 CLI/桌面跨端一致（黄金）',
    async () => {
      const e = await buildEngine(GOLDEN_CONFIG, GOLDEN_OPTS)
      const st = status(e)
      expect(st.hash).toBe(GOLDEN_HASH)
      expect(st.error).toBeNull()
      expect(st.key_count).toBeGreaterThan(20)
      expect(st.base_version).toMatch(/^\d+\.\d+\.\d+/)
    },
    TIMEOUT,
  )

  it(
    '位图尺寸 = dp × scale；RGBA 非空',
    async () => {
      const e = await buildEngine(GOLDEN_CONFIG, GOLDEN_OPTS)
      expect(e.width()).toBe(360 * 3)
      expect(e.height()).toBe(640 * 3)
      const st = status(e)
      expect(st.width).toBe(e.width())
      expect(st.scale).toBe(3)
      const rgba = e.baseRgba()
      expect(rgba.length).toBe(st.width * st.height * 4)
      // 不透明像素占比 > 5%（键面渲染出内容）
      let opaque = 0
      for (let i = 3; i < rgba.length; i += 4) if (rgba[i]! > 0) opaque++
      expect(opaque / (rgba.length / 4)).toBeGreaterThan(0.05)
    },
    TIMEOUT,
  )

  it(
    'JSON 配置直入与 YAML 文本等价',
    async () => {
      const e = await buildEngine(GOLDEN_CONFIG, GOLDEN_OPTS)
      const yamlHash = status(e).hash
      e.setConfigJson(JSON.stringify({ metadata: { app_name: 'T', app_version: '>=3.5.0' } }))
      expect(status(e).hash).toBe(yamlHash)
    },
    TIMEOUT,
  )

  it(
    '命中区 + 指针点按产生命令与输出',
    async () => {
      const e = await buildEngine(GOLDEN_CONFIG, GOLDEN_OPTS)
      const regions = JSON.parse(e.hitRegions()) as Array<{
        key_id: string
        x: number
        y: number
        w: number
        h: number
      }>
      expect(regions.length).toBeGreaterThanOrEqual(status(e).key_count)
      const a = regions.find(r => r.key_id === 'a' || r.key_id === 'A')
      expect(a, 'qwerty 基座 a 键').toBeTruthy()
      const cx = a!.x + a!.w / 2
      const cy = a!.y + a!.h / 2
      const down = JSON.parse(e.step(JSON.stringify({ type: 'down', x: cx, y: cy, t: 0 })))
      expect(down.pressing).toBe(true)
      const up = JSON.parse(e.step(JSON.stringify({ type: 'up', x: cx, y: cy, t: 80 })))
      expect(up.commands.length).toBeGreaterThan(0)
    },
    TIMEOUT,
  )

  it(
    '视图切换改场景；版本目录可用',
    async () => {
      const e = await buildEngine(GOLDEN_CONFIG, GOLDEN_OPTS)
      const h0 = status(e).hash
      e.setView('{"dark":"light"}')
      expect(status(e).hash).not.toBe(h0)
      e.setView('{"dark":"dark"}')
      expect(status(e).hash).not.toBe(h0)

      const m = await loadPreview()
      const versions = JSON.parse(m!.versionsJson()) as Array<{ version: string }>
      expect(versions.length).toBeGreaterThanOrEqual(5)
    },
    TIMEOUT,
  )
})
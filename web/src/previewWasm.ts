/**
 * 预览 WASM 绑定（阶段 6.1 方案 B）：`xime-preview-wasm` 加载器 + 类型。
 *
 * 与 config-core pkg 同一加载模式（动态 import + 单例）；渲染管线与
 * GPUI KeyboardPreview / CLI `preview render` 同源（场景哈希跨端一致，
 * 黄金见 `previewWasm.test.ts` 与 `xime-preview-wasm` golden 测试）。
 */

export interface PreviewStatus {
  hash: string
  key_count: number
  base_version: string | null
  section: string
  is_ascii: boolean
  shift: string
  mode: string
  width: number
  height: number
  scale: number
  width_dp: number
  height_dp: number
  candidates: string[] | null
  error: string | null
}

export interface StepFrame {
  commands: Array<Record<string, unknown>>
  output: string
  select_all: boolean
  shift?: string
  is_ascii: boolean
  section?: string
  selected_key?: string
  pressing: boolean
  overlay_nodes: number
}

export interface HitRegion {
  key_id: string
  pointer: string | null
  x: number
  y: number
  w: number
  h: number
}

/** wasm-bindgen 生成的 Preview 实例（结构类型，避免依赖生成 .d.ts）。 */
export interface PreviewEngine {
  setConfig(yaml: string): void
  setConfigJson(json: string): void
  setView(opts: string): void
  setTarget(target: string | null): void
  loadFont(data: Uint8Array): void
  baseRgba(): Uint8Array
  overlayRgba(): Uint8Array
  hitRegions(): string
  keyboardRect(): string
  clearOutput(): void
  step(ev: string): string
  status(): string
  sceneJson(): string
  width(): number
  height(): number
  free?(): void
}

/** wasm-bindgen 模块命名空间（`Preview` 为类导出，非顶层构造器）。 */
export interface PreviewModule {
  Preview: new (config: string, opts?: string | null) => PreviewEngine
  versionsJson(): string
  latestVersion(): string | null
}

/** 模块内部形态：另含 init 出口（浏览器 URL / vitest 字节）。 */
interface PreviewNs extends PreviewModule {
  default: (path?: unknown) => Promise<unknown>
  initSync: (bytes: Uint8Array) => void
}

let mod: PreviewModule | null = null
let lastError: string | null = null
let loading: Promise<PreviewModule | null> | null = null

export function previewReady(): boolean {
  return mod !== null
}

export function previewError(): string | null {
  return lastError
}

/** 加载预览 WASM（单飞；失败返回 null，调用方降级提示）。 */
export function loadPreview(): Promise<PreviewModule | null> {
  if (mod) return Promise.resolve(mod)
  if (!loading) {
    loading = (async () => {
      try {
        const m = (await import('./pkg-preview/xime_preview.js')) as unknown as PreviewNs
        const env = (globalThis as { process?: { env?: Record<string, string | undefined> } })
          .process?.env
        if (env?.VITEST) {
          // vitest node 环境：无静态服务器，default() 的 `fetch(import.meta.url)`
          // 会 404 → 读字节 initSync 同步实例化。首参走变量——避开 vite
          // asset 插件对 `new URL(字面量, import.meta.url)` 的 dev-server 改写
          const spec = 'node:fs'
          const fs = (await import(spec)) as { readFileSync(u: URL): Uint8Array }
          const wasmSpec = './pkg-preview/xime_preview_bg.wasm'
          m.initSync(fs.readFileSync(new URL(wasmSpec, import.meta.url)))
        } else {
          await m.default()
        }
        mod = m
        lastError = null
        return mod
      } catch (e) {
        lastError = e instanceof Error ? e.message : String(e)
        loading = null
        return null
      }
    })()
  }
  return loading
}

/** 视图参数 → opts JSON（setView/constructor 共用）。 */
export function viewOpts(o: {
  dark?: 'light' | 'dark' | 'followsystem'
  mode?: 'select' | 'interactive' | 'static'
  device?: string
  scheme?: string | null
}): string {
  return JSON.stringify(o)
}
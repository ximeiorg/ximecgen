import '@testing-library/jest-dom/vitest'

// monaco 模块级探测 + 剪贴板服务（jsdom 缺失面）
document.queryCommandSupported = (() => false) as never
Object.defineProperty(navigator, 'clipboard', {
  value: { write: async () => {}, read: async () => null, readText: async () => '' },
  configurable: true,
})
;(globalThis as Record<string, unknown>).ClipboardItem ??= class {
  constructor(_items: Record<string, Promise<string>>) {}
}
if (!window.matchMedia) {
  window.matchMedia = ((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener() {},
    removeListener() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent() { return false },
  })) as never
}

// jsdom 无 2d context（未装 canvas 包）：stub null 静音 "Not implemented"
// 噪声——StagePanel 位图断言走尺寸属性，像素/交互在引擎层（previewWasm.test.ts）
HTMLCanvasElement.prototype.getContext = (() => null) as never

// jsdom 无 ResizeObserver：固定 800×600 画布盒（fit 几何可算）
globalThis.ResizeObserver = class {
  private cb: ResizeObserverCallback
  constructor(cb: ResizeObserverCallback) {
    this.cb = cb
  }
  observe() {
    this.cb(
      [{ contentRect: { width: 800, height: 600 } } as unknown as ResizeObserverEntry],
      this as unknown as ResizeObserver,
    )
  }
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver
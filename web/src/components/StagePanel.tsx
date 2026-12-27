/**
 * 预览舞台（桌面 `render_stage` + `KeyboardPreview` 的 Web 复刻）：
 *
 * - 顶栏：预览舞台 › 布局段 + 基座徽章 ｜ 明暗快捷 seg ｜ 模式·设备 chip ｜
 *   布局下拉 ｜ 键盘｜YAML 开关
 * - 画布：Figma 画框标签、圆角画板 + 阴影、缩放条（适应/100%/重置）、
 *   ⌘/Ctrl 滚轮缩放 0.25–4×、滚动平移、取景（键盘裁切/设备整幅）
 * - 交互：指针 dp → InteractionMachine（按压/长按气泡/滑动/面板/输出区）
 * - 输出区：模拟态 + 可隐藏，「输出」标签 + 清空
 * - YAML 视图：桌面式标题（文件名·行数/格式化/错警/双向同步）+ Monaco
 *
 * 状态归属：`StageViewState` 由 App 持有（同桌面 Workspace），本组件与
 * `PreviewSettings` 皆为受控视图；手势量（viewZoom/pan）留舞台内部，
 * 重置经 `resetRef`（同桌面 `preview.reset_view()`）。
 * 像素来源：`xime-preview-wasm`（与 GPUI/CLI 同管线同哈希）。
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
// 随包字体（Vite 资产；assets/fonts 已有副本——`?url` 免二次进 public/）
import notoSansUrl from '../../../assets/fonts/NotoSansSC.ttf?url'
import chaiPuaUrl from '../../../assets/fonts/ChaiPUA-0.2.7-snow.ttf?url'
import { YamlEditor } from './YamlEditor'
import {
  deviceLabel, sectionsOf, schemeOptions,
  type StageDark, type StageViewState,
} from '../stageData'
import {
  loadPreview,
  type PreviewEngine,
  type PreviewStatus,
  type StepFrame,
} from '../previewWasm'

export interface StageValidation {
  errors: unknown[]
  warnings: unknown[]
}

interface Props {
  config: unknown
  yamlText: string
  onYamlChange: (yaml: string) => void
  onFormat: () => void
  parseError: string | null
  target: string
  view: StageViewState
  onView: (patch: Partial<StageViewState>) => void
  /** 重置缩放/平移句柄（预览设置「重置」按钮；同桌面 reset_view） */
  resetRef?: { current: (() => void) | null }
  /** 模板字体 URL（选模板后由 App 从配置 `keyboard.fonts` 解析） */
  fontUrls?: string[]
  validation?: StageValidation | null
}

const MODE_LABEL = { select: '选择', interactive: '模拟', static: '静态' } as const
const CAND_SAMPLE = ['你好', '曦码', '输入法']

// catppuccin-mocha 中性（与桌面 muted/border/rounded 语汇对齐）
const C = {
  bg: '#1e1e2e',
  canvas: '#181825',
  border: '#313244',
  fg: '#cdd6f4',
  muted: '#6c7086',
  pill: '#45475a',
  accent: '#8f73e2',
}

export function StagePanel({
  config, yamlText, onYamlChange, onFormat, parseError, target,
  view, onView, resetRef, fontUrls, validation,
}: Props) {
  // ―― 引擎 ――
  const baseRef = useRef<HTMLCanvasElement | null>(null)
  const ovRef = useRef<HTMLCanvasElement | null>(null)
  const artRef = useRef<HTMLDivElement | null>(null)
  const boxRef = useRef<HTMLDivElement | null>(null)
  const engRef = useRef<PreviewEngine | null>(null)
  const cfgRef = useRef(config)
  const pressRef = useRef<{ timer: number; t0: number } | null>(null)
  const fontSeen = useRef<Set<string>>(new Set())
  const hashRef = useRef<string>('')
  const statusRef = useRef<PreviewStatus | null>(null)
  const [status, setStatus] = useState<PreviewStatus | null>(null)
  const [output, setOutput] = useState('')
  const [bootError, setBootError] = useState<string | null>(null)

  // ―― 手势量（组件内部；重置经 resetRef）――
  const [viewZoom, setViewZoom] = useState(1)
  const [pan, setPan] = useState({ x: 0, y: 0 })
  const [box, setBox] = useState({ w: 0, h: 0 })

  const sections = useMemo(() => sectionsOf(config), [config])
  const schemes = useMemo(() => schemeOptions(config), [config])
  const stageSection = view.section || sections[0] || 'qwerty'

  // ―― 位图写入 ――
  const putLayer = (cv: HTMLCanvasElement | null, data: Uint8Array | null) => {
    const eng = engRef.current
    if (!eng || !cv) return
    const w = eng.width()
    const h = eng.height()
    if (cv.width !== w) cv.width = w
    if (cv.height !== h) cv.height = h
    const ctx = cv.getContext('2d')
    if (!ctx) return
    ctx.clearRect(0, 0, w, h)
    if (data && data.length) {
      ctx.putImageData(new ImageData(new Uint8ClampedArray(data), w, h), 0, 0)
    }
  }
  const paintOverlay = useCallback(() => {
    putLayer(ovRef.current, engRef.current?.overlayRgba() ?? null)
  }, [])
  const paint = useCallback(() => {
    putLayer(baseRef.current, engRef.current?.baseRgba() ?? null)
    paintOverlay()
  }, [paintOverlay])

  const refresh = useCallback(
    (fn: (eng: PreviewEngine) => void) => {
      const eng = engRef.current
      if (!eng) return
      fn(eng)
      try {
        const st = JSON.parse(eng.status()) as PreviewStatus
        hashRef.current = st.hash
        statusRef.current = st
        setStatus(st)
      } catch { /* ignore */ }
      paint()
    },
    [paint],
  )

  // ―― 启动 ――
  useEffect(() => {
    let dead = false
    void (async () => {
      const mod = await loadPreview()
      if (!mod) {
        setBootError('预览 WASM 不可用（运行 pnpm wasm:preview）')
        return
      }
      if (dead) return
      const eng = new mod.Preview('', JSON.stringify({ candidates: CAND_SAMPLE }))
      engRef.current = eng
      for (const u of [notoSansUrl, chaiPuaUrl]) {
        try {
          const r = await fetch(u)
          if (r.ok) eng.loadFont(new Uint8Array(await r.arrayBuffer()))
        } catch { /* 无字体降级 */ }
      }
      if (dead) return
      if (cfgRef.current) eng.setConfigJson(JSON.stringify(cfgRef.current))
      refresh(() => {})
    })()
    return () => { dead = true }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // ―― 配置 ――
  useEffect(() => {
    cfgRef.current = config
    if (engRef.current && config) refresh(eng => eng.setConfigJson(JSON.stringify(config)))
  }, [config, refresh])

  // ―― 目标版本 ――
  useEffect(() => {
    if (engRef.current) refresh(eng => eng.setTarget(target ?? null))
  }, [target, refresh])

  // ―― 视图（同桌面 preview_props 装配）――
  useEffect(() => {
    const eng = engRef.current
    if (!eng) return
    const opts: Record<string, unknown> = {
      dark: view.dark,
      mode: view.mode,
      device: view.device,
      scheme: view.schemeSel > 0 ? schemes[view.schemeSel] : null,
      candidates: view.candIdle ? [] : CAND_SAMPLE,
      backdrop: view.backdrop,
    }
    // 段防回弹：机器切段后 status.section 已新而 state 刚追平 → 不再下发
    if (!statusRef.current || view.section !== statusRef.current.section) {
      opts.section = stageSection
    }
    refresh(e => e.setView(JSON.stringify(opts)))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view.dark, view.mode, view.device, view.schemeSel, view.candIdle,
      view.backdrop, view.section, refresh])

  // ―― 模板字体 ――
  useEffect(() => {
    const eng = engRef.current
    if (!eng) return
    for (const u of fontUrls ?? []) {
      if (fontSeen.current.has(u)) continue
      fontSeen.current.add(u)
      void fetch(u)
        .then(r => (r.ok ? r.arrayBuffer() : null))
        .then(b => {
          if (b && engRef.current) {
            engRef.current.loadFont(new Uint8Array(b))
            paint()
          }
        })
        .catch(() => undefined)
    }
  }, [fontUrls, paint])

  // ―― 画布容器尺寸（fit 等比基准）――
  useEffect(() => {
    const el = boxRef.current
    if (!el) return
    const ro = new ResizeObserver(entries => {
      const r = entries[0]?.contentRect
      if (r) setBox({ w: r.width, h: r.height })
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [view.stageYaml])

  // ―― 取景/裁切/缩放几何 ――
  const kRect = useMemo(() => {
    if (!status) return null
    try {
      return JSON.parse(engRef.current?.keyboardRect() ?? 'null') as
        | { x: number; y: number; w: number; h: number }
        | null
    } catch { return null }
  }, [status])

  const geom = useMemo(() => {
    const w = status?.width ?? 0
    const h = status?.height ?? 0
    const crop = view.fit === 'keyboard' && kRect ? kRect : null
    const cropX = crop?.x ?? 0
    const cropY = crop?.y ?? 0
    const cropW = crop?.w ?? w
    const cropH = crop?.h ?? h
    if (!w || !h || !box.w || !box.h) return null
    const baseS = view.zoom === 'actual' ? 1 : Math.min(box.w / cropW, box.h / cropH)
    const s = view.zoom === 'actual' ? 1 : baseS * viewZoom
    return { w, h, cropX, cropY, s, dispW: cropW * s, dispH: cropH * s }
  }, [status, kRect, view.fit, view.zoom, viewZoom, box])

  const geomRef = useRef(geom)
  useEffect(() => { geomRef.current = geom }, [geom])

  // 画布在 geom 条件分支下延迟挂载：status/几何变化后补一次位图直贴
  useEffect(() => {
    if (status) paint()
  }, [status, geom, paint])

  const resetView = useCallback(() => {
    setViewZoom(1)
    setPan({ x: 0, y: 0 })
  }, [])
  if (resetRef) resetRef.current = resetView

  // ―― 手势：⌘/Ctrl 滚轮缩放（fit）、滚动平移 ――
  useEffect(() => {
    const el = boxRef.current
    if (!el || view.stageYaml) return
    const onWheel = (e: WheelEvent) => {
      e.preventDefault()
      if (e.ctrlKey || e.metaKey) {
        // 缩放（仅 fit；Actual 由滚动接管）
        if (view.zoom !== 'fit') return
        setViewZoom(z => Math.min(4, Math.max(0.25, z * (1 - e.deltaY / 500))))
        return
      }
      setPan(p => {
        const g = geomRef.current
        if (!g) return p
        const cx = Math.max(60, (g.dispW - box.w) / 2 + 60)
        const cy = Math.max(60, (g.dispH - box.h) / 2 + 60)
        return {
          x: Math.min(cx, Math.max(-cx, p.x - e.deltaX)),
          y: Math.min(cy, Math.max(-cy, p.y - e.deltaY)),
        }
      })
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    return () => el.removeEventListener('wheel', onWheel)
  }, [view.stageYaml, view.zoom, box])

  // ―― 交互：指针 → dp → 机器 ――
  const stepJson = useCallback(
    (ev: Record<string, unknown>): StepFrame | null => {
      const eng = engRef.current
      if (!eng) return null
      try {
        const before = hashRef.current
        const f = JSON.parse(eng.step(JSON.stringify(ev))) as StepFrame
        setOutput(f.output ?? '')
        const st = JSON.parse(eng.status()) as PreviewStatus
        // 机器切段 → section 状态跟随（下拉/徽章同步；view effect 防回弹）
        if (st.section !== statusRef.current?.section) {
          statusRef.current = st
          hashRef.current = st.hash
          setStatus(st)
          onView({ section: st.section })
        }
        if (st.hash !== before) paint()
        else paintOverlay()
        return f
      } catch { return null }
    },
    [paint, paintOverlay, onView],
  )

  const toDp = (e: React.PointerEvent): { x: number; y: number } | null => {
    const art = artRef.current
    const g = geomRef.current
    if (!art || !g || g.s <= 0) return null
    const r = art.getBoundingClientRect()
    // 画板左上 = 裁切原点：bitmap px = 局部 px + crop 偏移
    const vs = statusRef.current?.scale || 2
    return {
      x: ((e.clientX - r.left) + g.cropX * g.s) / g.s / vs,
      y: ((e.clientY - r.top) + g.cropY * g.s) / g.s / vs,
    }
  }

  const stopTicks = () => {
    if (pressRef.current) {
      clearInterval(pressRef.current.timer)
      pressRef.current = null
    }
  }

  const onPointerDown = (e: React.PointerEvent) => {
    if (view.mode === 'static') return // 静态态仅显示（同桌面 pointer_down 早退）
    const p = toDp(e)
    if (!p) return
    ;(e.currentTarget as Element).setPointerCapture?.(e.pointerId)
    const t0 = performance.now()
    stopTicks()
    const timer = window.setInterval(() => {
      stepJson({ type: 'tick', t: performance.now() - t0 })
    }, 30)
    pressRef.current = { timer, t0 }
    stepJson({ type: 'down', x: p.x, y: p.y, t: 0 })
  }

  const onPointerMove = (e: React.PointerEvent) => {
    if (!pressRef.current) return
    const p = toDp(e)
    if (p) stepJson({ type: 'move', x: p.x, y: p.y, t: performance.now() - pressRef.current.t0 })
  }

  const onPointerUp = (e: React.PointerEvent) => {
    const press = pressRef.current
    stopTicks()
    if (!press) return
    const p = toDp(e)
    stepJson({ type: 'up', x: p?.x ?? 0, y: p?.y ?? 0, t: performance.now() - press.t0 })
  }

  useEffect(() => stopTicks, [])

  // ―― 快捷键（桌面菜单同绑：⌘1/2/3 设备、⌘⇧D 明暗循环、⌘⇧M 模式循环）――
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey)) return
      const el = e.target as HTMLElement | null
      const inEditor = el?.tagName === 'INPUT' || el?.tagName === 'TEXTAREA' ||
        Boolean(el?.isContentEditable)
      if (inEditor && !e.shiftKey && !['1', '2', '3'].includes(e.key)) return
      if (e.key === '1') onView({ device: 'phoneportrait' })
      else if (e.key === '2') onView({ device: 'phonelandscape' })
      else if (e.key === '3') onView({ device: 'tablet' })
      else if (e.shiftKey && e.key.toLowerCase() === 'd') {
        const d: StageDark = view.dark === 'followsystem' ? 'light' : view.dark === 'light' ? 'dark' : 'followsystem'
        onView({ dark: d })
      } else if (e.shiftKey && e.key.toLowerCase() === 'm') {
        onView({ mode: view.mode === 'select' ? 'interactive' : view.mode === 'interactive' ? 'static' : 'select' })
      } else return
      e.preventDefault()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [view.dark, view.mode, onView])

  const clearOutput = () => {
    engRef.current?.clearOutput()
    setOutput('')
    paintOverlay()
  }

  // ―― 派生显示 ――
  const base = status?.base_version ?? null
  const degraded = base !== null && target !== 'latest' && base !== target
  const errN = validation?.errors?.length ?? 0
  const warnN = validation?.warnings?.length ?? 0
  const yamlLineCount = yamlText
    ? yamlText.split('\n').length - (yamlText.endsWith('\n') ? 1 : 0)
    : 0
  const dw = status?.width_dp ?? 360
  const dh = status?.height_dp ?? 640

  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100%', minWidth: 0, background: C.canvas }}>
      {/* ―― 顶栏（44px）―― */}
      <div style={{
        height: 44, flexShrink: 0, display: 'flex', alignItems: 'center',
        justifyContent: 'space-between', gap: 12, padding: '0 12px',
        background: C.bg, borderBottom: `1px solid ${C.border}`,
      }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
          <span style={{ fontSize: 13, fontWeight: 600, color: C.fg }}>预览舞台</span>
          <span style={{ fontSize: 12, color: C.muted }}>›</span>
          <span style={{
            fontSize: 13, fontWeight: 500, color: C.fg,
            overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
          }}>
            {view.stageYaml ? 'xime.custom.yaml' : stageSection}
          </span>
          <span style={{
            marginLeft: 4, borderRadius: 6, background: C.pill, padding: '2px 8px',
            fontSize: 11, color: C.muted, whiteSpace: 'nowrap',
          }}>
            {`Xime ${target === 'latest' ? '最新' : target}${base ? ` · 基座 ${base}` : ''}${degraded ? ' · 降级近似' : ''}`}
          </span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          {!view.stageYaml && (
            <>
              {/* 明暗快捷 seg（跟随系统留在预览设置三态） */}
              <div style={{ display: 'flex', gap: 2, padding: 2, borderRadius: 6, background: C.canvas }}>
                {([['light', '☀ 浅'], ['dark', '☾ 深']] as Array<[StageDark, string]>).map(([v, label]) => (
                  <button
                    key={v}
                    title={v === 'light' ? '浅色' : '深色'}
                    onClick={() => onView({ dark: view.dark === v ? 'followsystem' : v })}
                    style={{
                      border: 'none', borderRadius: 4, cursor: 'pointer', fontSize: 11,
                      padding: '3px 8px',
                      background: view.dark === v ? C.pill : 'transparent',
                      color: view.dark === v ? C.fg : C.muted,
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
              {/* 模式·设备 chip（点击循环模式；⌘⇧M 同效） */}
              <button
                title="预览模式循环（⌘⇧M）"
                onClick={() => onView({ mode: view.mode === 'select' ? 'interactive' : view.mode === 'interactive' ? 'static' : 'select' })}
                style={{
                  display: 'flex', alignItems: 'center', gap: 5, border: 'none',
                  borderRadius: 6, background: C.canvas, padding: '4px 8px',
                  fontSize: 11, color: C.muted, cursor: 'pointer', whiteSpace: 'nowrap',
                }}
              >
                <span style={{ width: 6, height: 6, borderRadius: 999, background: C.accent }} />
                {`${MODE_LABEL[view.mode]} · ${deviceLabel(view.device)}`}
              </button>
              <span style={{ fontSize: 11, color: C.muted }}>布局</span>
              <select
                value={stageSection}
                onChange={e => onView({ section: e.target.value })}
                style={{
                  width: 168, padding: '4px 6px', border: `1px solid ${C.border}`,
                  borderRadius: 6, background: C.bg, color: C.fg, fontSize: 12, cursor: 'pointer',
                }}
              >
                {(sections.length ? sections : ['qwerty']).map(s => (
                  <option key={s} value={s}>{s}</option>
                ))}
              </select>
            </>
          )}
          {/* 键盘｜YAML 开关 */}
          <div style={{ display: 'flex', gap: 2, padding: 2, borderRadius: 6, background: C.canvas }}>
            {([['键盘', false], ['YAML', true]] as Array<[string, boolean]>).map(([label, on]) => (
              <button
                key={label}
                onClick={() => onView({ stageYaml: on })}
                style={{
                  border: 'none', borderRadius: 4, cursor: 'pointer', fontSize: 11, padding: '3px 8px',
                  background: view.stageYaml === on ? '#2a2a3c' : 'transparent',
                  color: view.stageYaml === on ? C.fg : C.muted,
                }}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* ―― 内容区 ―― */}
      {view.stageYaml ? (
        <div style={{
          flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column',
          overflow: 'hidden', padding: 10,
        }}>
          <div style={{
            flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column',
            overflow: 'hidden', borderRadius: 10, border: `1px solid ${C.border}`,
            background: C.bg,
          }}>
            <YamlEditor
              value={yamlText}
              onChange={onYamlChange}
              parseError={parseError}
              onFormat={onFormat}
              dirty={parseError !== null}
              title={`xime.custom.yaml · ${yamlLineCount} 行`}
              meta={`${errN} 错 / ${warnN} 警 · 与表单双向同步`}
            />
          </div>
        </div>
      ) : (
        <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
          {/* 输出区（模拟态 + 开关） */}
          {view.mode === 'interactive' && view.outputVisible && (
            <div style={{
              flexShrink: 0, display: 'flex', alignItems: 'center', gap: 8,
              margin: '10px 12px 0', padding: '5px 10px', borderRadius: 8,
              background: C.bg, border: `1px solid ${C.border}`,
            }}>
              <span style={{ fontSize: 11, fontWeight: 500, color: C.muted }}>输出</span>
              <div style={{
                flex: 1, overflow: 'hidden', fontSize: 13, whiteSpace: 'nowrap',
                textOverflow: 'ellipsis', color: output ? C.fg : C.muted,
                fontFamily: 'ui-monospace, monospace',
              }}>
                {output || '点按按键模拟上屏…'}
              </div>
              {output && (
                <button
                  onClick={clearOutput}
                  style={{
                    border: 'none', borderRadius: 6, cursor: 'pointer', fontSize: 11,
                    padding: '2px 6px', background: 'transparent', color: C.muted,
                  }}
                >
                  清空
                </button>
              )}
            </div>
          )}

          {/* 画布 */}
          <div
            ref={boxRef}
            style={{
              position: 'relative', flex: 1, minHeight: 0, overflow: 'hidden',
              background: C.canvas, padding: 28,
            }}
          >
            {/* 画板标签（Figma 画框名风格） */}
            <div style={{
              position: 'absolute', top: 10, left: 12, display: 'flex', alignItems: 'center',
              gap: 4, fontSize: 11, color: C.muted, zIndex: 2, pointerEvents: 'none',
            }}>
              <span>⌗</span>
              <span>{`${stageSection} · ${deviceLabel(view.device)} · ${dw}×${dh}`}</span>
            </div>

            {/* 画板容器（Fit 居中；Actual 滚动） */}
            <div style={{
              width: '100%', height: '100%', display: 'flex',
              alignItems: view.zoom === 'actual' ? 'flex-start' : 'center',
              justifyContent: view.zoom === 'actual' ? 'flex-start' : 'center',
              overflow: view.zoom === 'actual' ? 'auto' : 'hidden',
            }}>
              {geom ? (
                <div
                  ref={artRef}
                  style={{
                    position: 'relative', flexShrink: 0,
                    width: geom.dispW, height: geom.dispH,
                    marginLeft: pan.x, marginTop: pan.y,
                    borderRadius: 12, overflow: 'hidden',
                    boxShadow: '0 12px 32px rgba(0,0,0,0.45)',
                    background: C.bg,
                  }}
                >
                  <canvas
                    ref={baseRef}
                    style={{
                      position: 'absolute',
                      width: geom.w * geom.s, height: geom.h * geom.s,
                      left: -geom.cropX * geom.s, top: -geom.cropY * geom.s,
                    }}
                  />
                  <canvas
                    ref={ovRef}
                    style={{
                      position: 'absolute',
                      width: geom.w * geom.s, height: geom.h * geom.s,
                      left: -geom.cropX * geom.s, top: -geom.cropY * geom.s,
                      cursor: view.mode === 'static' ? 'default' : 'pointer',
                    }}
                    onPointerDown={onPointerDown}
                    onPointerMove={onPointerMove}
                    onPointerUp={onPointerUp}
                    onPointerCancel={onPointerUp}
                  />
                </div>
              ) : (
                <div style={{ color: C.muted, fontSize: 13 }}>
                  {bootError ?? (status ? '布局中…' : '渲染中…')}
                </div>
              )}
            </div>

            {/* 右下角浮动缩放条 */}
            <div style={{
              position: 'absolute', bottom: 12, right: 12, display: 'flex', alignItems: 'center',
              gap: 2, padding: 2, borderRadius: 8, background: C.bg,
              border: `1px solid ${C.border}`, boxShadow: '0 4px 12px rgba(0,0,0,0.35)',
            }}>
              {([['fit', '适应'], ['actual', '100%']] as Array<['fit' | 'actual', string]>).map(([v, label]) => (
                <button
                  key={v}
                  onClick={() => { onView({ zoom: v }); if (v === 'fit') resetView() }}
                  style={{
                    height: 24, padding: '0 8px', border: 'none', borderRadius: 6,
                    cursor: 'pointer', fontSize: 11, fontWeight: 500,
                    background: view.zoom === v ? C.pill : 'transparent',
                    color: view.zoom === v ? C.fg : C.muted,
                  }}
                >
                  {label}
                </button>
              ))}
              <span style={{ width: 1, height: 16, background: C.border, margin: '0 2px' }} />
              <button
                title="重置缩放 / 平移"
                onClick={() => { onView({ zoom: 'fit' }); resetView() }}
                style={{
                  width: 24, height: 24, border: 'none', borderRadius: 6, cursor: 'pointer',
                  background: 'transparent', color: C.muted, fontSize: 13,
                }}
              >
                ⟲
              </button>
            </div>
          </div>

          {/* 错误条（场景构建错误承接旧帧；与桌面同语义） */}
          {status?.error && (
            <div style={{
              flexShrink: 0, padding: '6px 12px', fontSize: 11, color: '#f38ba8',
              whiteSpace: 'pre-wrap', borderTop: `1px solid ${C.border}`,
            }}>
              {status.error}
            </div>
          )}
        </div>
      )}
    </div>
  )
}
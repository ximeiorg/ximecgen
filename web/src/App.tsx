import { useState, useCallback, useEffect, useRef } from 'react'
import { StagePanel } from './components/StagePanel'
import { PreviewSettings } from './components/PreviewSettings'
import { EditorPanel } from './components/EditorPanel'
import { TemplatePicker } from './components/TemplatePicker'
import { ValidationPanel } from './components/ValidationPanel'
import { fetchLayoutIndex, fetchTemplate, templateFontUrls, type TemplateEntry } from './data/templates'
import {
  loadWasm, wasmReady, error as wasmError,
  parseYaml, toYaml, validateConfig, getDescriptors, applyOps,
} from './wasm'
import { loadPreview } from './previewWasm'
import { STAGE_VIEW_DEFAULT, type StageViewState } from './stageData'

const FALLBACK_YAML = `metadata:
  app_name: Xime
  app_version: ">=2.5.0"
  platform: android
  config_version: 1
  modified_time: "2026-07-05"
`

/**
 * 工作台（桌面 Workspace 的 Web 复刻骨架）：
 * 顶栏（品牌/模板/目标版本/校验/导出）+ 三栏——左表单 288 ｜ 预览舞台 ｜
 * 右预览设置 360。舞台状态 `StageViewState` 在此持有（同桌面字段归属）。
 */
export default function App() {
  const [ready, setReady] = useState(false)
  const [config, setConfig] = useState<any>(null)
  const [yamlText, setYamlText] = useState(FALLBACK_YAML)
  const [parseError, setParseError] = useState<string | null>(null)
  const [validation, setValidation] = useState<any>({ valid: true, errors: [], warnings: [] })
  const [descriptors, setDescriptors] = useState<any[]>([])
  const [showTemplates, setShowTemplates] = useState(false)
  const [loadingTemplate, setLoadingTemplate] = useState<string | null>(null)
  const [templateError, setTemplateError] = useState<string | null>(null)
  const [templates, setTemplates] = useState<TemplateEntry[] | null>(null)
  const [showValidation, setShowValidation] = useState(false)
  /** 目标版本（预览 resolve + 兼容；`latest` 缺省） */
  const [target, setTarget] = useState('latest')
  const [versions, setVersions] = useState<string[]>([])
  /** 模板字体 URL（jsDelivr raw；舞台增量加载） */
  const [fontUrls, setFontUrls] = useState<string[]>([])
  /** 舞台状态（桌面 Workspace 同表；舞台/预览设置受控） */
  const [view, setView] = useState<StageViewState>(STAGE_VIEW_DEFAULT)
  const stageResetRef = useRef<(() => void) | null>(null)
  const validateTimer = useRef<number | undefined>(undefined)

  const onView = useCallback((patch: Partial<StageViewState>) => {
    setView(v => ({ ...v, ...patch }))
  }, [])

  // 初始化 WASM + 模板 + 版本目录（网络优先，失败回退内置）
  useEffect(() => {
    ;(async () => {
      const ok = await loadWasm()
      setReady(true)
      if (!ok) return
      setDescriptors(getDescriptors<any[]>() ?? [])
      // 版本目录（预览 WASM 出口；独立加载不阻塞）
      void loadPreview().then(m => {
        if (!m) return
        try {
          const list = (JSON.parse(m.versionsJson()) as Array<{ version: string }>)
            .map(v => v.version)
            .filter(v => !v.includes('-'))
          setVersions(list)
        } catch { /* ignore */ }
      })
      // 默认加载布局子索引的第一个模板；失败时用最小兜底
      const idx = await fetchLayoutIndex()
      setTemplates(idx ?? [])
      const yaml = (idx && idx.length ? await fetchTemplate(idx[0]) : null) ?? FALLBACK_YAML
      const parsed = parseYaml(yaml)
      if (parsed) {
        setConfig(parsed)
        setYamlText(yaml)
        if (idx && idx.length) setFontUrls(templateFontUrls(parsed, idx[0]))
      }
    })()
  }, [])

  // 校验防抖（300ms，与 Android 端一致）
  useEffect(() => {
    if (!config || !wasmReady()) return
    window.clearTimeout(validateTimer.current)
    validateTimer.current = window.setTimeout(() => {
      setValidation(validateConfig(config) ?? { valid: false, errors: [], warnings: [] })
    }, 300)
    return () => window.clearTimeout(validateTimer.current)
  }, [config, ready])

  /** 批量应用 ops：唯一编辑入口（表单 → YAML 双向同步：源码跟随重生成）。 */
  const dispatch = useCallback((ops: unknown[]) => {
    if (!ops.length) return
    const updated = applyOps(config, ops)
    if (updated) {
      setConfig(updated)
      // 桌面「与表单双向同步」：非 YAML 编辑来源的重生成（YAML 编辑走 handleYamlChange）
      const yaml = toYaml(updated)
      if (yaml) {
        setYamlText(yaml)
        setParseError(null)
      }
    } else if (wasmError()) console.warn('applyOps 失败:', wasmError())
  }, [config])

  /** YAML 编辑 → 解析回 config（解析失败时保留上一个有效版本并提示）。 */
  const handleYamlChange = useCallback((yaml: string) => {
    setYamlText(yaml)
    const parsed = wasmReady() ? parseYaml(yaml) : null
    if (parsed) {
      setConfig(parsed)
      setParseError(null)
    } else {
      setParseError(wasmError() ?? '无法解析')
    }
  }, [])

  /** 用 Rust 的 toYaml 做规范化输出，即格式化（注释不保留，同桌面）。 */
  const handleFormat = useCallback(() => {
    if (!config || !wasmReady()) return
    const yaml = toYaml(config)
    if (yaml) {
      setYamlText(yaml)
      setParseError(null)
    }
  }, [config])

  /** 应用模板：拉取 jsDelivr 上的官方示例（无兜底，失败提示）。 */
  const handleTemplate = useCallback(async (entry: TemplateEntry) => {
    if (loadingTemplate) return
    setLoadingTemplate(entry.id)
    setTemplateError(null)
    const yaml = await fetchTemplate(entry)
    setLoadingTemplate(null)
    if (!yaml) {
      setTemplateError('拉取失败或内容不完整，请检查网络后重试')
      return
    }
    const parsed = wasmReady() ? parseYaml(yaml) : null
    if (parsed) {
      setConfig(parsed)
      setYamlText(yaml)
      setParseError(null)
      setShowTemplates(false)
      // 模板字体（jsDelivr raw；无 repo/版本记录则空）
      setFontUrls(templateFontUrls(parsed, entry))
    } else {
      setParseError(wasmError() ?? '模板解析失败')
      setTemplateError('模板解析失败：' + (wasmError() ?? '未知错误'))
    }
  }, [loadingTemplate])

  /** 导出当前配置 YAML（下载）。 */
  const handleExport = useCallback(() => {
    const yaml = config ? toYaml(config) : null
    if (!yaml) return
    const blob = new Blob([yaml], { type: 'text/yaml' })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = 'xime.custom.yaml'
    a.click()
    URL.revokeObjectURL(a.href)
  }, [config])

  const errCount = validation?.errors?.length ?? 0
  const warnCount = validation?.warnings?.length ?? 0

  return (
    <div style={{ height: '100vh', display: 'flex', flexDirection: 'column', background: '#1e1e2e', color: '#cdd6f4' }}>
      {/* 顶栏 */}
      <header style={{
        flexShrink: 0, padding: '8px 16px', borderBottom: '1px solid #313244',
        display: 'flex', alignItems: 'center', gap: 12,
      }}>
        <span style={{ fontSize: 14, fontWeight: 600 }}>Xime Config Generator</span>
        <div style={{ marginLeft: 'auto', display: 'flex', gap: 10, alignItems: 'center', fontSize: 12 }}>
          {versions.length > 0 && (
            <select
              value={target}
              onChange={e => setTarget(e.target.value)}
              title="目标 Xime 版本（预览 resolve）"
              style={{
                padding: '4px 8px', border: '1px solid #45475a', borderRadius: 6,
                background: '#1e1e2e', color: '#cdd6f4', fontSize: 12, cursor: 'pointer',
              }}
            >
              <option value="latest">最新 {versions[0]}</option>
              {versions.map(v => <option key={v} value={v}>{v}</option>)}
            </select>
          )}
          <button onClick={() => setShowTemplates(true)} style={{
            padding: '4px 12px', border: '1px solid #45475a', borderRadius: 6,
            background: 'transparent', color: '#cdd6f4', cursor: 'pointer', fontSize: 12,
          }}>模板</button>
          {!ready && <span style={{ color: '#6c7086' }}>加载引擎…</span>}
          {ready && !wasmReady() && <span style={{ color: '#f38ba8' }}>WASM 不可用（运行 pnpm run wasm）</span>}
          {errCount > 0 && <span style={{ color: '#f38ba8' }}>✗ {errCount} 错误</span>}
          {errCount === 0 && warnCount > 0 && <span style={{ color: '#f9e2af' }}>⚠ {warnCount} 提示</span>}
          {errCount === 0 && warnCount === 0 && config && <span style={{ color: '#a6e3a1' }}>✓ 校验通过</span>}
          {(errCount > 0 || warnCount > 0) && (
            <button onClick={() => setShowValidation(v => !v)} style={{
              padding: '4px 10px', border: '1px solid #45475a', borderRadius: 6,
              background: 'transparent', color: '#cdd6f4', cursor: 'pointer', fontSize: 12,
            }}>{showValidation ? '收起详情' : '详情'}</button>
          )}
          {config && <button onClick={handleExport} style={{
            padding: '4px 12px', border: '1px solid #45475a', borderRadius: 6,
            background: 'transparent', color: '#cdd6f4', cursor: 'pointer', fontSize: 12,
          }}>导出 YAML</button>}
        </div>
      </header>

      {/* 校验详情条（W2 收进右栏检查器「校验」页签） */}
      {showValidation && (errCount > 0 || warnCount > 0) && (
        <div style={{ flexShrink: 0, padding: '0 16px', borderBottom: '1px solid #313244', background: '#181825' }}>
          <ValidationPanel validation={validation} />
        </div>
      )}

      {/* 三栏工作台 */}
      <main style={{ flex: 1, display: 'flex', overflow: 'hidden', minHeight: 0 }}>
        <div style={{ width: 288, flexShrink: 0, overflow: 'auto', borderRight: '1px solid #313244', padding: '0 12px' }}>
          <EditorPanel config={config} descriptors={descriptors} onDispatch={dispatch} />
        </div>
        <div style={{ flex: 1, minWidth: 0 }}>
          <StagePanel
            config={config}
            yamlText={yamlText}
            onYamlChange={handleYamlChange}
            onFormat={handleFormat}
            parseError={parseError}
            target={target}
            view={view}
            onView={onView}
            resetRef={stageResetRef}
            fontUrls={fontUrls}
            validation={validation}
          />
        </div>
        <div style={{ width: 360, flexShrink: 0, borderLeft: '1px solid #313244' }}>
          <PreviewSettings
            config={config}
            view={view}
            onView={onView}
            onResetView={() => stageResetRef.current?.()}
          />
        </div>
      </main>

      <TemplatePicker
        open={showTemplates}
        templates={templates}
        loadingId={loadingTemplate}
        error={templateError}
        onClose={() => setShowTemplates(false)}
        onPick={handleTemplate}
      />
    </div>
  )
}
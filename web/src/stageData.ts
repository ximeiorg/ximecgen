/**
 * 舞台数据助手（与桌面 `sections_of` / `device_label` / 方案选项同语义）。
 */

/** 配置键盘 section：`keyboard` 下带键定义的段（可切换键盘页）。
 * 保留键与 `*_tablet` 设备变体不进下拉（桌面 `sections_of` 同表）。 */
export function sectionsOf(config: unknown): string[] {
  const kb = (config as { keyboard?: unknown } | null)?.keyboard
  if (!kb || typeof kb !== 'object') return []
  const reserved = new Set(['colors', 'key', 'shadow', 'background', 'fonts', 'actions'])
  const out: string[] = []
  for (const [k, v] of Object.entries(kb as Record<string, unknown>)) {
    if (reserved.has(k) || k.endsWith('_tablet')) continue
    if (!v || typeof v !== 'object') continue
    const s = v as Record<string, unknown>
    if (s.keys !== undefined || s.layout !== undefined || s.type !== undefined ||
        s.schemas !== undefined || s.side_symbols !== undefined) {
      out.push(k)
    }
  }
  return out
}

/** 设备档显示名（画布标签/摘要 chip；与桌面 `device_label` 同表）。 */
export function deviceLabel(d: string): string {
  switch (d) {
    case 'phonelandscape': return '手机横屏'
    case 'tablet': return '平板'
    case 'floating': return '浮窗'
    default: return '手机竖屏'
  }
}

/** 配色方案选项：默认 + config `color_schemes` 键（舞台方案试看）。 */
export function schemeOptions(config: unknown): string[] {
  const schemes = (config as { color_schemes?: unknown } | null)?.color_schemes
  if (!schemes || typeof schemes !== 'object') return ['默认']
  return ['默认', ...Object.keys(schemes as Record<string, unknown>)]
}

// ―― 舞台状态（桌面 Workspace 字段同表；App 持有，舞台/预览设置受控）――

export type StageDark = 'followsystem' | 'light' | 'dark'
export type StageMode = 'select' | 'interactive' | 'static'
export type StageFit = 'keyboard' | 'device'
export type StageZoom = 'fit' | 'actual'
export type StageBackdrop = 'none' | 'warm' | 'cool' | 'night'

export interface StageViewState {
  dark: StageDark
  mode: StageMode
  device: string
  /** 布局段（'' = sections 首段） */
  section: string
  /** 配色方案下标（0 = 默认） */
  schemeSel: number
  candIdle: boolean
  backdrop: StageBackdrop
  fit: StageFit
  zoom: StageZoom
  outputVisible: boolean
  stageYaml: boolean
}

export const STAGE_VIEW_DEFAULT: StageViewState = {
  dark: 'followsystem',
  mode: 'select',
  device: 'phoneportrait',
  section: '',
  schemeSel: 0,
  candIdle: false,
  backdrop: 'none',
  fit: 'keyboard',
  zoom: 'fit',
  outputVisible: true,
  stageYaml: false,
}
/**
 * 右栏「预览设置」（桌面 `render_preview_controls` 复刻）：
 * Figma 属性面板风格——分区标题 + 紧凑行 + 分段控件 + 下拉。
 *
 * 输出：显示输出区开关。
 * 设备与外观：设备 / 明暗（三态）/ 配色方案 / 候选栏（示例/空闲）。
 * 画布：缩放（适应/100%）/ 取景（键盘/设备）/ 玻璃背景 / 重置缩放平移。
 */
import { schemeOptions, type StageViewState } from '../stageData'

interface Props {
  config: unknown
  view: StageViewState
  onView: (patch: Partial<StageViewState>) => void
  onResetView: () => void
}

const C = {
  bg: '#1e1e2e',
  canvas: '#181825',
  border: '#313244',
  fg: '#cdd6f4',
  muted: '#6c7086',
  pill: '#45475a',
}

function Seg<T extends string>({
  id, options, value, onPick,
}: {
  id: string
  options: Array<[T, string]>
  value: T
  onPick: (v: T) => void
}) {
  return (
    <div
      role="group"
      aria-label={id}
      style={{ display: 'flex', alignItems: 'center', gap: 2, padding: 2, width: '100%', borderRadius: 6, background: C.canvas }}
    >
      {options.map(([v, label]) => (
        <button
          key={v}
          data-pc={`${id}-${label}`}
          onClick={() => onPick(v)}
          style={{
            flex: 1, height: 24, padding: '0 4px', borderRadius: 4, cursor: 'pointer',
            fontSize: 12, fontWeight: 500, whiteSpace: 'nowrap', border: 'none',
            background: value === v ? C.pill : 'transparent',
            color: value === v ? C.fg : C.muted,
          }}
        >
          {label}
        </button>
      ))}
    </div>
  )
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, padding: '4px 0' }}>
      <span style={{ fontSize: 11, color: C.muted, flexShrink: 0 }}>{label}</span>
      <div style={{ width: 176, flexShrink: 0, display: 'flex', justifyContent: 'flex-end' }}>{children}</div>
    </div>
  )
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div style={{
      display: 'flex', flexDirection: 'column', gap: 2,
      padding: '10px 12px', borderBottom: `1px solid ${C.border}`,
    }}>
      <div style={{ paddingBottom: 4, fontSize: 11, fontWeight: 600, color: C.fg, opacity: 0.78 }}>{title}</div>
      {children}
    </div>
  )
}

export function PreviewSettings({ config, view, onView, onResetView }: Props) {
  const schemes = schemeOptions(config)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100%', overflowY: 'auto', background: C.bg }}>
      <Section title="输出">
        <Row label="显示输出区">
          <button
            role="switch"
            aria-checked={view.outputVisible}
            aria-label="显示输出区"
            onClick={() => onView({ outputVisible: !view.outputVisible })}
            style={{
              width: 32, height: 18, borderRadius: 999, border: 'none', cursor: 'pointer',
              background: view.outputVisible ? '#8f73e2' : C.pill, position: 'relative',
            }}
          >
            <span style={{
              position: 'absolute', top: 2, left: view.outputVisible ? 16 : 2,
              width: 14, height: 14, borderRadius: 999, background: '#fff',
              transition: 'left 120ms ease',
            }} />
          </button>
        </Row>
      </Section>

      <Section title="设备与外观">
        <Row label="设备">
          <Seg
            id="dev"
            options={[['phoneportrait', '竖屏'], ['phonelandscape', '横屏'], ['tablet', '平板']]}
            value={view.device}
            onPick={v => onView({ device: v })}
          />
        </Row>
        <Row label="明暗">
          <Seg
            id="dark"
            options={[['followsystem', '系统'], ['light', '浅色'], ['dark', '深色']]}
            value={view.dark}
            onPick={v => onView({ dark: v })}
          />
        </Row>
        <Row label="配色方案">
          <select
            value={view.schemeSel}
            onChange={e => onView({ schemeSel: Number(e.target.value) })}
            style={{
              width: '100%', padding: '4px 6px', border: `1px solid ${C.border}`,
              borderRadius: 6, background: C.canvas, color: C.fg, fontSize: 12, cursor: 'pointer',
            }}
          >
            {schemes.map((s, i) => (
              <option key={s} value={i}>{i === 0 ? '默认' : s}</option>
            ))}
          </select>
        </Row>
        <Row label="候选栏">
          <Seg
            id="cand"
            options={[['0', '示例'], ['1', '空闲']]}
            value={view.candIdle ? '1' : '0'}
            onPick={v => onView({ candIdle: v === '1' })}
          />
        </Row>
      </Section>

      <Section title="画布">
        <Row label="缩放">
          <Seg
            id="zoom"
            options={[['fit', '适应'], ['actual', '100%']]}
            value={view.zoom}
            onPick={v => onView({ zoom: v })}
          />
        </Row>
        <Row label="取景">
          <Seg
            id="fit"
            options={[['keyboard', '键盘'], ['device', '设备']]}
            value={view.fit}
            onPick={v => onView({ fit: v })}
          />
        </Row>
        <Row label="玻璃背景">
          <Seg
            id="backdrop"
            options={[['none', '无'], ['warm', '暖色'], ['cool', '冷色'], ['night', '夜色']]}
            value={view.backdrop}
            onPick={v => onView({ backdrop: v })}
          />
        </Row>
        <div style={{ paddingTop: 8 }}>
          <button
            onClick={onResetView}
            style={{
              width: '100%', height: 28, border: `1px solid ${C.border}`, borderRadius: 6,
              background: 'transparent', color: C.fg, cursor: 'pointer', fontSize: 12,
              display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 6,
            }}
          >
            ⟲ 重置缩放 / 平移
          </button>
        </div>
      </Section>
    </div>
  )
}
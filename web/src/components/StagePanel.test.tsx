import { cleanup, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { StagePanel } from './StagePanel'
import { STAGE_VIEW_DEFAULT, type StageViewState } from '../stageData'

afterEach(cleanup)

/** 引擎就绪等待（WASM 加载 + 场景构建，jsdom 下放宽）。 */
const READY = 60_000

const MINIMAL_CONFIG = {
  metadata: { app_name: 'T', app_version: '>=3.5.0' },
}

/** JS 常量（JSX 属性字符串里 `\n` 是字面量）。 */
const YAML_TEXT = 'metadata:\n  app_name: T\n'

function makeView(patch: Partial<StageViewState> = {}): StageViewState {
  return { ...STAGE_VIEW_DEFAULT, ...patch }
}

/** 受控壳（同 App 归属：view 状态在外部持有）。 */
function Harness({ view: initial }: { view: StageViewState }) {
  const [view, setView] = useState(initial)
  return (
    <StagePanel
      config={MINIMAL_CONFIG}
      yamlText={YAML_TEXT}
      onYamlChange={() => {}}
      onFormat={() => {}}
      parseError={null}
      target="latest"
      view={view}
      onView={p => setView(v => ({ ...v, ...p }))}
      fontUrls={[]}
      validation={{ errors: [], warnings: [] }}
    />
  )
}

describe('StagePanel（桌面舞台复刻）', () => {
  it(
    '顶栏 + 双 canvas + 画板标签 + 缩放条就绪',
    async () => {
      const { container } = render(<Harness view={makeView()} />)
      // 顶栏即时元素
      expect(screen.getByText('预览舞台')).toBeInTheDocument()
      expect(screen.getByText('布局')).toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'YAML' })).toBeInTheDocument()
      expect(screen.getByRole('button', { name: '适应' })).toBeInTheDocument()
      expect(screen.getByRole('button', { name: '100%' })).toBeInTheDocument()
      // 引擎就绪：画板标签（段 · 设备 · dp）+ canvas 尺寸 = dp×scale(2)
      await waitFor(
        () => {
          expect(screen.getByText(/qwerty · 手机竖屏 · 360×640/)).toBeInTheDocument()
          const canvases = container.querySelectorAll('canvas')
          expect(canvases).toHaveLength(2)
          expect(canvases[0]).toHaveAttribute('width', '720')
          expect(canvases[0]).toHaveAttribute('height', '1280')
        },
        { timeout: READY },
      )
      // 基座徽章
      expect(screen.getByText(/Xime 最新 · 基座 \d+\.\d+\.\d+/)).toBeInTheDocument()
    },
    READY,
  )

  it(
    '键盘｜YAML 开关：YAML 视图出桌面式标题栏',
    async () => {
      render(<Harness view={makeView({ stageYaml: true })} />)
      // 标题（行数）+ 错警 + 同步注记 + 格式化按钮
      expect(screen.getByText(/xime\.custom\.yaml · 2 行/)).toBeInTheDocument()
      expect(screen.getByText('0 错 / 0 警 · 与表单双向同步')).toBeInTheDocument()
      expect(screen.getByRole('button', { name: '格式化' })).toBeInTheDocument()
      // YAML 视图下键盘控件收起
      expect(screen.queryByText('布局')).not.toBeInTheDocument()
    },
    READY,
  )

  it(
    '模式 chip 循环 + 模拟态输出区出现',
    async () => {
      render(<Harness view={makeView()} />)
      await waitFor(() => expect(screen.getByText(/选择 · 手机竖屏/)).toBeInTheDocument(), { timeout: READY })
      const chip = screen.getByTitle('预览模式循环（⌘⇧M）')
      await userEvent.click(chip)
      expect(screen.getByText(/模拟 · 手机竖屏/)).toBeInTheDocument()
      // 输出区（outputVisible 默认开）
      expect(screen.getByText('输出')).toBeInTheDocument()
      expect(screen.getByText('点按按键模拟上屏…')).toBeInTheDocument()
    },
    READY,
  )
})
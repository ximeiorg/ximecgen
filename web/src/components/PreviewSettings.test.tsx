import { cleanup, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useRef, useState } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { PreviewSettings } from './PreviewSettings'
import { STAGE_VIEW_DEFAULT, type StageViewState } from '../stageData'

afterEach(cleanup)

const CONFIG = {
  color_schemes: { lavender_purple: {}, mono_dark: {} },
}

function Harness({ view: initial }: { view: StageViewState }) {
  const [view, setView] = useState(initial)
  const picks = useRef<string[]>([])
  return (
    <div>
      <PreviewSettings
        config={CONFIG}
        view={view}
        onView={p => {
          picks.current.push(...Object.entries(p).map(([k, v]) => `${k}=${String(v)}`))
          setView(v => ({ ...v, ...p }))
        }}
        onResetView={() => {}}
      />
      <span data-testid="picks">{picks.current.join(',')}</span>
    </div>
  )
}

describe('PreviewSettings（桌面预览设置复刻）', () => {
  it('三个分区 + 全控件在位', () => {
    render(<Harness view={STAGE_VIEW_DEFAULT} />)
    for (const s of ['输出', '设备与外观', '画布']) {
      expect(screen.getByText(s)).toBeInTheDocument()
    }
    expect(screen.getByRole('switch', { name: '显示输出区' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'dev' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'dark' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'cand' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'zoom' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'fit' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'backdrop' })).toBeInTheDocument()
    // 配色方案：默认 + config color_schemes
    expect(screen.getByDisplayValue('默认')).toBeInTheDocument()
    expect(screen.getByText(/重置缩放 \/ 平移/)).toBeInTheDocument()
  })

  it('分段控件点击 → patch 下发', async () => {
    render(<Harness view={STAGE_VIEW_DEFAULT} />)
    await userEvent.click(screen.getByText('横屏'))
    await userEvent.click(screen.getByText('深色'))
    await userEvent.click(screen.getByText('空闲'))
    await userEvent.click(screen.getByText('夜色'))
    await userEvent.click(screen.getByRole('switch', { name: '显示输出区' }))
    const picks = screen.getByTestId('picks').textContent ?? ''
    expect(picks).toContain('device=phonelandscape')
    expect(picks).toContain('dark=dark')
    expect(picks).toContain('candIdle=true')
    expect(picks).toContain('backdrop=night')
    expect(picks).toContain('outputVisible=false')
  })

  it('明暗三态含跟随系统（舞台头快捷 seg 只有浅/深两态）', () => {
    render(<Harness view={STAGE_VIEW_DEFAULT} />)
    const dark = screen.getByRole('group', { name: 'dark' })
    const labels = [...dark.querySelectorAll('button')].map(b => b.textContent)
    expect(labels).toEqual(['系统', '浅色', '深色'])
    // 缺省跟随系统高亮
    expect(dark.querySelector('button')?.style.background).toBeTruthy()
  })
})
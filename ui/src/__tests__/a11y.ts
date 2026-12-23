// Accessibility checks for tests: axe-core over a mounted component.
import axe from 'axe-core'

/**
 * The axe violations inside `root`, one line per element. Colour contrast needs real layout,
 * which jsdom lacks (the design tokens are checked by hand), and `region` is about whole
 * pages, so both are off.
 */
export async function a11yViolations(root: Element = document.body): Promise<string[]> {
  const result = await axe.run(root, {
    resultTypes: ['violations'],
    rules: {
      'color-contrast': { enabled: false },
      region: { enabled: false },
    },
  })
  return result.violations.flatMap((v) =>
    v.nodes.map(
      (n) =>
        `${v.id}: ${n.target.join(' ')} — ${n.failureSummary?.split('\n')[1]?.trim() ?? v.help}`,
    ),
  )
}

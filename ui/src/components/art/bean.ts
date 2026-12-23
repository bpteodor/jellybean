/**
 * The Jellybean shape, drawn for this project: a plump kidney bean on a 40 × 26 grid, with a
 * shallow dent along the bottom. Used by the app mark, the illustrations and the hero backdrop.
 */
export const BEAN_PATH =
  'M8.5 3.6C14.2-.6 21.3 2.9 27.2 1.9 34.6.6 40.2 5.6 39.3 12.9 38.4 20.6 31.4 25.3 23 23.4 17.8 22.2 13.6 25.9 7.6 23.6 1.2 21.1.4 9.6 8.5 3.6Z'
/** The bean's shine, in the same coordinates. */
export const BEAN_SHINE = { cx: 13.5, cy: 7.6, rx: 6.2, ry: 2.4, rotate: -16 }
export const BEAN_WIDTH = 40
export const BEAN_HEIGHT = 26

/** Candy colours (CSS custom properties from tokens.css). */
export const CANDY = [
  'var(--candy-cherry)',
  'var(--candy-tangerine)',
  'var(--candy-lemon)',
  'var(--candy-lime)',
  'var(--candy-blueberry)',
  'var(--candy-grape)',
  'var(--candy-berry)',
] as const

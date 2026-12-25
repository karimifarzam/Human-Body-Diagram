/** Places for labels as near as can be to where they want to be, at least `gap` apart and in the same order */
export function spread(want: number[], gap: number, top: number, bottom: number): number[] {
  const blocks: { sum: number; n: number }[] = []
  want.forEach((w, i) => {
    let b = { sum: w - i * gap, n: 1 }
    for (let a = blocks.at(-1); a && a.sum / a.n > b.sum / b.n; a = blocks.at(-1)) {
      blocks.pop()
      b = { sum: a.sum + b.sum, n: a.n + b.n }
    }
    blocks.push(b)
  })
  const at = blocks.flatMap((b) => Array<number>(b.n).fill(b.sum / b.n)).map((v, i) => v + i * gap)
  // Against the lower edge first, then the upper, which wins where there are too many
  const over = Math.max(0, (at.at(-1) ?? 0) - bottom), under = Math.max(0, top - ((at[0] ?? top) - over))
  return at.map((v) => v - over + under)
}

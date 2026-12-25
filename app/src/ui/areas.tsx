// Where the lymph comes from that passes through some nodes, and how much of it.
import type { CSSProperties } from 'react'
import { amount, type Area } from '../case/drain.ts'

export const Areas = ({ list, tone }: { list: Area[]; tone: string }) => (
  <ul className="areas">
    {list.map((a) => (
      <li key={a.name + a.side}>
        <span>{a.name}{a.side && list.some((b) => b.name === a.name && b.side !== a.side) && ` (${a.side === 'l' ? 'left' : 'right'})`}</span>
        <small>{amount(a.share)}</small>
        <i className="share" style={{ '--v': a.share, '--tone': tone } as CSSProperties} />
      </li>
    ))}
  </ul>
)

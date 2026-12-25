// A small set of line icons drawn for this app on a 20 px grid.
import type { ReactNode } from 'react'

const Icon = ({ children, size = 20 }: { children: ReactNode; size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
)

export const SearchIcon = () => <Icon><circle cx="9" cy="9" r="5.25" /><path d="m13 13 3.75 3.75" /></Icon>
export const SettingsIcon = () => <Icon><path d="M3 6.5h7M14.5 6.5H17M3 13.5h2.5M10 13.5h7" /><circle cx="12.25" cy="6.5" r="2.1" /><circle cx="7.75" cy="13.5" r="2.1" /></Icon>
export const PlayIcon = () => <Icon><path d="M7 4.6v10.8c0 .5.6.8 1 .5l7.8-5.4c.4-.2.4-.8 0-1L8 4.1c-.4-.3-1 0-1 .5Z" fill="currentColor" stroke="none" /></Icon>
export const PauseIcon = () => <Icon><path d="M7.2 5v10M12.8 5v10" strokeWidth="2.8" /></Icon>
export const CloseIcon = () => <Icon><path d="m5.5 5.5 9 9M14.5 5.5l-9 9" /></Icon>
export const ChevronIcon = () => <Icon size={16}><path d="m6 8 4 4 4-4" /></Icon>
export const BackIcon = () => <Icon><path d="m12 4.500-5.500 5.500 5.500 5.500" /></Icon>
export const NextIcon = () => <Icon><path d="m8 4.500 5.500 5.500-5.500 5.500" /></Icon>
export const WholeIcon = () => <Icon><circle cx="10" cy="4.4" r="1.9" /><path d="M6 9.2c1-.9 2.400-1.300 4-1.300s3 .4 4 1.300M10 8v4.200M10 12.200 7.900 17M10 12.200l2.100 4.800" /></Icon>
export const EnterIcon = () => <Icon size={16}><path d="M15 5v4.500a1.500 1.500 0 0 1-1.500 1.500H5m0 0 3-3m-3 3 3 3" /></Icon>
export const BodyTab = () => <Icon size={22}><circle cx="10" cy="4.200" r="2" /><path d="M5.500 9.600C6.600 8.500 8.200 8 10 8s3.400.5 4.500 1.600M10 8v4.500l-2.200 5M10 12.500l2.200 5" /></Icon>
export const MoveTab = () => <Icon size={22}><path d="M3 14.500c2.600 0 3.400-8.500 7-8.500s4.400 8.500 7 8.500" /><circle cx="10" cy="6" r="1.700" fill="currentColor" stroke="none" /></Icon>
export const BloodTab = () => <Icon size={22}><path d="M2.500 10.500h3.200l1.500-2 1.900 6 2.500-10.500 1.900 8 1-1.500h3" /></Icon>
export const SignalTab = () => <Icon size={22}><circle cx="4.500" cy="5" r="1.900" /><circle cx="15.500" cy="15" r="1.900" /><path d="M6.400 5H11a2.500 2.500 0 0 1 0 5H9a2.500 2.500 0 0 0 0 5h4.600" /></Icon>

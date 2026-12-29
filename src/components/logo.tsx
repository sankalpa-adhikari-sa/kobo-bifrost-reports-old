/** The app's icon (src-tauri/icons/icon.svg), without the empty edge desktop icons have. */
export function Logo({ size }: { size: number }) {
  return (
    <svg viewBox="64 64 896 896" width={size} height={size} aria-hidden="true">
      <rect x="64" y="64" width="896" height="896" rx="208" fill="#1f6b3f" />
      <rect x="248" y="248" width="528" height="528" rx="56" fill="#fff" />
      <path d="M248 304a56 56 0 0 1 56-56h416a56 56 0 0 1 56 56v88H248z" fill="#bfe3cc" />
      <path d="M248 520h528M248 648h528M424 392v384" stroke="#1f6b3f" strokeOpacity=".28" strokeWidth="20" />
      <path d="M468 590l88 88 184-204" fill="none" stroke="#1f6b3f" strokeWidth="68" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

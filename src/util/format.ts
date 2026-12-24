/** Format a byte-per-second transfer rate for display. */
export function formatSpeed(bytesPerSecond: number): string {
  if (bytesPerSecond < 1024) return `${bytesPerSecond.toFixed(0)} B/s`
  if (bytesPerSecond < 1048576) return `${(bytesPerSecond / 1024).toFixed(1)} KiB/s`
  return `${(bytesPerSecond / 1048576).toFixed(1)} MiB/s`
}

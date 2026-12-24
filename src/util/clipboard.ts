import { pclText } from '@/api/pclLocale'
import sideTip from '@/composables/sideTip'

/**
 * Copy text to the clipboard and show a localized toast notification.
 * Returns `true` when the write succeeded.
 */
export async function copyToClipboard(
  text: string | null | undefined,
  successMessage?: string,
  failureMessage?: string,
): Promise<boolean> {
  if (!text) return false
  try {
    await navigator.clipboard.writeText(text)
    sideTip.show(successMessage ?? pclText('Proto.Link.Copied'), 'success')
    return true
  } catch (error) {
    console.warn('Clipboard copy failed', error)
    sideTip.show(failureMessage ?? String(error), 'warn')
    return false
  }
}

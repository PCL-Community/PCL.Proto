import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import { pclText } from '@/api/pclLocale'

/**
 * Fetch an image URL (data URL or asset URL), prompt the user for a PNG save path,
 * and persist it via Tauri's `save_profile_skin` command.
 * Returns `true` if saved, `false` if cancelled by the user.
 */
export async function saveSkinToFile(
  imageUrl: string,
  defaultName: string,
  dialogTitle: string,
): Promise<boolean> {
  const response = await fetch(imageUrl)
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  const bytes = new Uint8Array(await response.arrayBuffer())
  const chunks: string[] = []
  for (let index = 0; index < bytes.length; index += 0x8000) {
    chunks.push(String.fromCharCode(...bytes.subarray(index, index + 0x8000)))
  }
  const destination = await save({
    title: dialogTitle,
    defaultPath: `${defaultName}.png`,
    filters: [{ name: pclText('Launch.Skin.SaveDialog.Filter'), extensions: ['png'] }],
  })
  if (!destination) return false
  await invoke('save_profile_skin', { destination, image: btoa(chunks.join('')) })
  return true
}

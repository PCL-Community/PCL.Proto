import { computed, ref, watch, type Ref } from 'vue'
import { pclText } from '@/api/pclLocale'
import { popupNativeMenu } from '@/util/nativeMenu'
import { showUnavailable } from '@/util/showUnavailable'
import type { InstanceResourceEntry } from '@/api/instanceResources'

export interface ResourceSelectionHost {
  items: Ref<InstanceResourceEntry[]>
  toggle: (entry: InstanceResourceEntry) => Promise<void>
  setEnabled: (entries: InstanceResourceEntry[], enabled: boolean) => Promise<void>
  remove: (entries: InstanceResourceEntry[]) => Promise<void>
}

export const RESOURCE_SELECTION_ACTIONS = [
  { id: 'Update', key: 'Instance.Resource.Update', icon: 'upload' },
  { id: 'Enable', key: 'Instance.Resource.Enable', icon: 'circle-check' },
  { id: 'Disable', key: 'Instance.Resource.Disable', icon: 'circle-minus' },
  { id: 'Favorites', key: 'Instance.Resource.Favorite', icon: 'heart' },
  { id: 'Share', key: 'Instance.Resource.ShareSelected', icon: 'share-2' },
  { id: 'Delete', key: 'Common.Action.Delete', icon: 'trash-2' },
] as const

export function useResourceSelection(resources: ResourceSelectionHost) {
  const selected = ref(new Set<string>())
  const sort = ref('ResourceName')

  // Keep enabled/disabled toggled items selected even after their `.disabled` suffix changes.
  watch(resources.items, (entries, previous) => {
    const paths = new Set(entries.map((entry) => entry.path))
    for (const path of selected.value) {
      if (paths.has(path)) continue
      const old = previous.find((entry) => entry.path === path)
      const renamed =
        old && entries.find((entry) => entry.name === old.name && entry.enabled !== old.enabled)
      selected.value.delete(path)
      if (renamed) selected.value.add(renamed.path)
    }
  })

  const selectedEntries = computed(() =>
    resources.items.value.filter((entry) => selected.value.has(entry.path)),
  )

  function chooseSort(event: MouseEvent) {
    void popupNativeMenu(
      event.currentTarget as Element,
      ['ResourceName', 'FileName', 'AddTime', 'FileSize'].map((key) => ({
        text: pclText(`Instance.Resource.Sort.${key}`),
        action: () => {
          sort.value = key
        },
      })),
    )
  }

  function select(id: string, checked: boolean) {
    if (checked) selected.value.add(id)
    else selected.value.delete(id)
  }

  function toggleItem(id: string) {
    const entry = resources.items.value.find((item) => item.path === id)
    if (entry) void resources.toggle(entry)
  }

  function runSelection(action: string) {
    const chosen = selectedEntries.value
    if (action === 'Enable') void resources.setEnabled(chosen, true)
    else if (action === 'Disable') void resources.setEnabled(chosen, false)
    else if (action === 'Delete') void resources.remove(chosen)
    else {
      showUnavailable()
      return
    }
    selected.value.clear()
  }

  function selectionDisabled(action: string) {
    if (action === 'Enable') return !selectedEntries.value.some((entry) => !entry.enabled)
    if (action === 'Disable') return !selectedEntries.value.some((entry) => entry.enabled)
    return ['Update', 'Favorites', 'Share'].includes(action)
  }

  return {
    selected,
    sort,
    selectedEntries,
    selectionActions: RESOURCE_SELECTION_ACTIONS,
    chooseSort,
    select,
    toggleItem,
    runSelection,
    selectionDisabled,
  }
}
